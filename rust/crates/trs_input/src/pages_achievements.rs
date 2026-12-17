//! The achievements menu's gamepad points (`UIAchievementsMenu.cs` 197-223 `SetupGamepadPoints`, called from `Draw` at cs 136),
//! plan 71, sub-step 9c8b, and the `OnActivate` point change (cs 177-196, `ChangePoint(3002)` when the gamepad UI is on).
//!
//! The points: 3000 the back panel, 3001 the outer container (`_outerContainer`), then one point per category button
//! (`_categoryButtons`, four of them: `UIToggleImage`s, 3002-3005). The screen has no snap points: the centres are the caller's
//! (`GetInnerDimensions().ToRectangle().Center`), and the achievement list items have no gamepad points here, so the list's
//! scroll is not part of this layout.
//!
//! Vanilla quirks kept: `Shortcuts.BackButtonCommand = 3` (the output `back_button_command`); the category row's last button
//! links Right to -4 and the first Left to -3 (the end values); `Shortcuts.FANCYUI_HIGHEST_INDEX` is written for each category
//! (the last write is the output `fancyui_highest_index`, and it is absent when there are no categories, as C# writes nothing).
//!
//! Vanilla differences: none intended.

use crate::gamepad_helper::{pt_mut, set_position, PointCtx, PointStore, END_LEFT, END_RIGHT};

/// `UILinkPointNavigator.Shortcuts.BackButtonCommand = 3` (`SetupGamepadPoints`, cs 199).
pub const BACK_BUTTON_COMMAND: i32 = 3;

/// The back panel's point (`int num = 3000`).
pub const BACK_POINT: i32 = 3000;

/// The outer container's point (`num + 1`).
pub const OUTER_POINT: i32 = 3001;

/// The point `OnActivate` changes to when the gamepad UI is on (`ChangePoint(3002)`, cs 191-193): the first category button.
pub const ON_ACTIVATE_POINT: i32 = 3002;

/// The inputs of the achievements menu's `SetupGamepadPoints`.
pub struct AchievementsLayoutIn<'a> {
    /// `_backpanel.GetInnerDimensions().ToRectangle().Center.ToVector2()` (unscaled).
    pub back_center: (f32, f32),
    /// `_outerContainer.GetInnerDimensions().ToRectangle().Center.ToVector2()` (unscaled).
    pub outer_center: (f32, f32),
    /// `_categoryButtons[i].GetInnerDimensions().ToRectangle().Center.ToVector2()` for each button, in order (unscaled).
    pub category_centers: &'a [(f32, f32)],
}

/// What the achievements menu's setup changes outside the points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AchievementsLayoutOut {
    /// `Shortcuts.BackButtonCommand` (3).
    pub back_button_command: i32,
    /// `Shortcuts.FANCYUI_HIGHEST_INDEX` after the category loop (the last category point), `None` when there are no categories.
    pub fancyui_highest_index: Option<i32>,
}

/// `SetupGamepadPoints(spriteBatch)` (UIAchievementsMenu.cs 197-223). The positions go through `SetPosition` (times
/// `UIScale`); the links are written as C# writes them.
pub fn setup_gamepad_points(store: &mut dyn PointStore, ctx: &PointCtx, input: &AchievementsLayoutIn) -> AchievementsLayoutOut {
    set_position(store, ctx, BACK_POINT, input.back_center);
    set_position(store, ctx, OUTER_POINT, input.outer_center);

    {
        let p = pt_mut(store, BACK_POINT);
        p.unlink();
        p.up = OUTER_POINT;
    }
    let mut num2 = OUTER_POINT;
    {
        let p = pt_mut(store, num2);
        p.unlink();
        p.up = num2 + 1;
        p.down = BACK_POINT;
    }

    let count = input.category_centers.len();
    let mut highest = None;
    for (i, centre) in input.category_centers.iter().enumerate() {
        num2 += 1;
        highest = Some(num2);
        set_position(store, ctx, num2, *centre);
        let p = pt_mut(store, num2);
        p.unlink();
        p.left = if i == 0 { END_LEFT } else { num2 - 1 };
        p.right = if i == count - 1 { END_RIGHT } else { num2 + 1 };
        p.down = BACK_POINT;
    }

    AchievementsLayoutOut { back_button_command: BACK_BUTTON_COMMAND, fancyui_highest_index: highest }
}

/// The `OnActivate` point change (cs 191-193): `ChangePoint(3002)` when `PlayerInput.UsingGamepadUI`, else nothing.
pub fn on_activate_change_point(using_gamepad_ui: bool) -> Option<i32> {
    if using_gamepad_ui {
        Some(ON_ACTIVATE_POINT)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad_helper::fixture::{ctx, MapStore};

    fn store() -> MapStore {
        MapStore::with_points(3000, 10, 1005)
    }

    /// Four categories, UIScale 2: centres are doubled. Expected links (cs 199-222): 3000 up 3001; 3001 up 3002, down 3000;
    /// 3002 left -3 (first), right 3003; 3005 left 3004, right -4 (last); every category down 3000 and up -1 (unlinked).
    #[test]
    fn four_categories_with_scaled_positions() {
        let centres = [(1.0, 1.0), (2.0, 2.0), (3.0, 3.0), (4.0, 4.0)];
        let mut s = store();
        let mut c = ctx();
        c.ui_scale = 2.0;
        let out = setup_gamepad_points(&mut s, &c, &AchievementsLayoutIn { back_center: (10.0, 20.0), outer_center: (30.0, 40.0), category_centers: &centres });
        assert_eq!(out.back_button_command, 3);
        assert_eq!(out.fancyui_highest_index, Some(3005));

        let b = s.point(3000).unwrap();
        assert_eq!((b.position, b.left, b.right, b.up, b.down), ((20.0, 40.0), END_LEFT, END_RIGHT, 3001, -2));
        let o = s.point(3001).unwrap();
        assert_eq!((o.position, o.left, o.right, o.up, o.down), ((60.0, 80.0), END_LEFT, END_RIGHT, 3002, 3000));

        let first = s.point(3002).unwrap();
        assert_eq!((first.position, first.left, first.right, first.up, first.down), ((2.0, 2.0), -3, 3003, -1, 3000));
        let mid = s.point(3003).unwrap();
        assert_eq!((mid.left, mid.right, mid.down), (3002, 3004, 3000));
        let last = s.point(3005).unwrap();
        assert_eq!((last.position, last.left, last.right, last.up, last.down), ((8.0, 8.0), 3004, -4, -1, 3000));
    }

    /// No category buttons: the back and outer points are still linked; FANCYUI_HIGHEST_INDEX is not written (`None`).
    #[test]
    fn no_categories_writes_no_highest_index() {
        let mut s = store();
        let out = setup_gamepad_points(&mut s, &ctx(), &AchievementsLayoutIn { back_center: (1.0, 1.0), outer_center: (2.0, 2.0), category_centers: &[] });
        assert_eq!(out.fancyui_highest_index, None);
        assert_eq!(s.point(3001).unwrap().up, 3002);
    }

    /// A single category is both the first (Left -3) and the last (Right -4).
    #[test]
    fn one_category_is_both_ends() {
        let mut s = store();
        let out = setup_gamepad_points(&mut s, &ctx(), &AchievementsLayoutIn { back_center: (1.0, 1.0), outer_center: (2.0, 2.0), category_centers: &[(5.0, 5.0)] });
        assert_eq!(out.fancyui_highest_index, Some(3002));
        let p = s.point(3002).unwrap();
        assert_eq!((p.left, p.right, p.down), (-3, -4, 3000));
    }

    #[test]
    fn on_activate_moves_to_the_first_category_only_with_the_gamepad_ui() {
        assert_eq!(on_activate_change_point(true), Some(3002));
        assert_eq!(on_activate_change_point(false), None);
    }
}
