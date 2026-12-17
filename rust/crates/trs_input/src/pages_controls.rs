//! The controls screen's gamepad side (`UIManageControls.cs` 961-1098, plan 71, sub-step 9c8a): the link layout of the screen
//! (`SetupGamepadPoints`: the seven buttons 3000-3006, then the list's snap points from 3007), the `ForceMoveTo` hand-over
//! from the rebinding lock (`PlayerInput.UpdateInput`, PlayerInput.cs 885-895, already in `input_update` as
//! `InputEffect::ForceMoveTo`), and the gamepad `Func`s of the eight slider rows (`UIManageControls.cs` 457-650, the ids
//! 1000-1008 except 1006; the `HandleSliderHorizontalInput` helper is `links_initializer::slider_horizontal`).
//!
//! The screen's own values are the caller's: the button centres and the list's snap points and clip (from `trs_ui`), the
//! profile (`PlayerInput.CurrentProfile`), `Shortcuts.INV_MOVE_OPTION_CD` and `Shortcuts.FANCYUI_HIGHEST_INDEX` (in
//! `link_navigator::Shortcuts`), and the stick (`PlayerInput.GamepadThumbstickLeft`, in `InputState`).
//!
//! The rebinding lock: the navigator lock and the memo of the last point live in `InputState` (rebinding.rs, 9d1). The
//! screen reads none of the listening flags (UIManageControls.cs has no `ListenFor` or `NavigatorRebindingLock` read); its
//! only share is the `ForceMoveTo` value, which [`ControlsPageState::apply_effect`] takes from `InputEffect::ForceMoveTo`.
//!
//! Vanilla quirks kept: the `Thin` branch consumes two snap points (its own loop increment runs after the second point is
//! handled inside the branch); a `Thin` point whose partner is missing still links the first one; `Shortcuts.BackButtonCommand`
//! is 4 here (the back button of this screen).
//!
//! Vanilla differences: none intended.

use crate::gamepad_helper::{cull_points_out_of_element_area, pt_mut, set_position, ClipRect, ElementPoint, PointCtx, PointStore};
use crate::input_state::InputEffect;
use crate::links_initializer::slider_horizontal;
use crate::profile::PlayerInputProfile;

/// `UILinkPointNavigator.Shortcuts.BackButtonCommand = 4` (`SetupGamepadPoints`, cs 964).
pub const BACK_BUTTON_COMMAND: i32 = 4;

/// The first point of the screen (`int num = 3000`, cs 963). The buttons are `3000..=3006`, the list's points start at
/// `3007` (`num + 7`).
pub const FIRST_POINT: i32 = 3000;

/// The first list point (`num + 7`).
pub const FIRST_LIST_POINT: i32 = 3007;

/// The id of the page-1 button Up target (`3001` in the `Thin`/`Wide` first-row rules, cs 1011 and 1036).
const FIRST_ROW_UP: i32 = 3001;

/// The gamepad `Func` of one slider row: `sliderIDInPage` 1000-1008 (1006 is not a slider). Each variant names the profile
/// field the row sets (UIManageControls.cs 457-650).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManageSlider {
    /// `sp3` (1000): `TriggersDeadzone`, dead zone `InterfaceDeadzoneX`, sensitivity 0.35.
    TriggersDeadzone,
    /// `sp4` (1001): `InterfaceDeadzoneX` itself, dead zone 0.35, sensitivity 0.35 (both literal).
    InterfaceDeadzoneX,
    /// `sp5` (1002): `LeftThumbstickDeadzoneX`, dead zone `InterfaceDeadzoneX`, sensitivity 0.35.
    LeftThumbstickDeadzoneX,
    /// `sp6` (1003): `LeftThumbstickDeadzoneY`.
    LeftThumbstickDeadzoneY,
    /// `sp7` (1004): `RightThumbstickDeadzoneX`.
    RightThumbstickDeadzoneX,
    /// `sp8` (1005): `RightThumbstickDeadzoneY`.
    RightThumbstickDeadzoneY,
    /// `sp18` (1007): `HotbarRadialHoldTimeRequired` (-1 is 1.0; 301 steps), dead zone `InterfaceDeadzoneX`, sensitivity 0.5.
    HotbarRadialHold,
    /// `sp19` (1008): `InventoryMoveCD` (4 to 12), dead zone `InterfaceDeadzoneX`, sensitivity 0.5; has a cooldown.
    InventoryMoveCd,
}

impl ManageSlider {
    /// `sliderIDInPage` of the row (`UIKeybindingSliderItem` ctor argument; trs_ui's `slider_id` gives the same numbers).
    pub fn id(self) -> i32 {
        match self {
            ManageSlider::TriggersDeadzone => 1000,
            ManageSlider::InterfaceDeadzoneX => 1001,
            ManageSlider::LeftThumbstickDeadzoneX => 1002,
            ManageSlider::LeftThumbstickDeadzoneY => 1003,
            ManageSlider::RightThumbstickDeadzoneX => 1004,
            ManageSlider::RightThumbstickDeadzoneY => 1005,
            ManageSlider::HotbarRadialHold => 1007,
            ManageSlider::InventoryMoveCd => 1008,
        }
    }

    /// The row of a `sliderIDInPage`; `None` for 1006 and every other number.
    pub fn from_id(id: i32) -> Option<ManageSlider> {
        [
            ManageSlider::TriggersDeadzone,
            ManageSlider::InterfaceDeadzoneX,
            ManageSlider::LeftThumbstickDeadzoneX,
            ManageSlider::LeftThumbstickDeadzoneY,
            ManageSlider::RightThumbstickDeadzoneX,
            ManageSlider::RightThumbstickDeadzoneY,
            ManageSlider::HotbarRadialHold,
            ManageSlider::InventoryMoveCd,
        ]
        .into_iter()
        .find(|s| s.id() == id)
    }
}

/// `Utils.GetLerpValue(from, to, t, clamped: true)` (Utils.cs 315-345): the position of `t` between `from` and `to`, clamped
/// to 0 and 1 for the two orders.
pub fn get_lerp_value_clamped(from: f32, to: f32, t: f32) -> f32 {
    if from < to {
        if t < from {
            return 0.0;
        }
        if t > to {
            return 1.0;
        }
    } else {
        if t < to {
            return 1.0;
        }
        if t > from {
            return 0.0;
        }
    }
    (t - from) / (to - from)
}

/// The gamepad `Func` of one slider row (`UIKeybindingSliderItem` runs it while the row is hovered and editing is allowed,
/// UIKeybindingSliderItem.cs 105-108: the caller checks those two). `stick_x` is `PlayerInput.GamepadThumbstickLeft.X`;
/// `inv_move_option_cd` is `Shortcuts.INV_MOVE_OPTION_CD` (only the inventory row reads it).
pub fn slider_gamepad_action(slider: ManageSlider, profile: &mut PlayerInputProfile, inv_move_option_cd: &mut i32, stick_x: f32) {
    match slider {
        ManageSlider::TriggersDeadzone => {
            let dead = profile.interface_deadzone_x;
            profile.triggers_deadzone = slider_horizontal(profile.triggers_deadzone, 0.0, 0.95, stick_x, dead, 0.35);
        }
        ManageSlider::InterfaceDeadzoneX => {
            profile.interface_deadzone_x = slider_horizontal(profile.interface_deadzone_x, 0.0, 0.95, stick_x, 0.35, 0.35);
        }
        ManageSlider::LeftThumbstickDeadzoneX => {
            let dead = profile.interface_deadzone_x;
            profile.left_thumbstick_deadzone_x = slider_horizontal(profile.left_thumbstick_deadzone_x, 0.0, 0.95, stick_x, dead, 0.35);
        }
        ManageSlider::LeftThumbstickDeadzoneY => {
            let dead = profile.interface_deadzone_x;
            profile.left_thumbstick_deadzone_y = slider_horizontal(profile.left_thumbstick_deadzone_y, 0.0, 0.95, stick_x, dead, 0.35);
        }
        ManageSlider::RightThumbstickDeadzoneX => {
            let dead = profile.interface_deadzone_x;
            profile.right_thumbstick_deadzone_x = slider_horizontal(profile.right_thumbstick_deadzone_x, 0.0, 0.95, stick_x, dead, 0.35);
        }
        ManageSlider::RightThumbstickDeadzoneY => {
            let dead = profile.interface_deadzone_x;
            profile.right_thumbstick_deadzone_y = slider_horizontal(profile.right_thumbstick_deadzone_y, 0.0, 0.95, stick_x, dead, 0.35);
        }
        ManageSlider::HotbarRadialHold => {
            let hold = profile.hotbar_radial_hold_time_required;
            let current = if hold == -1 { 1.0 } else { hold as f32 / 301.0 };
            let current = slider_horizontal(current, 0.0, 1.0, stick_x, profile.interface_deadzone_x, 0.5);
            // `(int)(currentValue * 301f)`: truncation toward zero, as C#.
            profile.hotbar_radial_hold_time_required = (current * 301.0) as i32;
            if profile.hotbar_radial_hold_time_required as f32 == 301.0 {
                profile.hotbar_radial_hold_time_required = -1;
            }
        }
        ManageSlider::InventoryMoveCd => {
            if *inv_move_option_cd > 0 {
                *inv_move_option_cd -= 1;
            }
            if *inv_move_option_cd == 0 {
                let lerp = get_lerp_value_clamped(4.0, 12.0, profile.inventory_move_cd as f32);
                let num = slider_horizontal(lerp, 0.0, 1.0, stick_x, profile.interface_deadzone_x, 0.5);
                if lerp != num {
                    *inv_move_option_cd = 8;
                    // `Math.Sign(num - lerp)`: here the two differ, so the sign is -1 or +1.
                    let step = if num - lerp < 0.0 { -1 } else { 1 };
                    profile.inventory_move_cd = (profile.inventory_move_cd + step).clamp(4, 12);
                }
            }
        }
    }
}

/// The seven button centres of the screen (`GetInnerDimensions().ToRectangle().Center`, device-independent screen units,
/// before `SetPosition` scales them by `UIScale`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlsButtons {
    pub back: (f32, f32),
    pub keyboard: (f32, f32),
    pub gamepad: (f32, f32),
    pub profile: (f32, f32),
    pub vs1: (f32, f32),
    pub vs2: (f32, f32),
    pub style: (f32, f32),
}

/// The screen's inputs for one `SetupGamepadPoints` call.
pub struct ControlsLayoutIn<'a> {
    pub buttons: ControlsButtons,
    /// `_uilist.GetSnapPoints()`, in the tree's order (the caller maps `trs_ui`'s `SnapPoint`s one to one).
    pub list_snaps: &'a [ElementPoint],
    /// `_uilist.GetClippingRectangle(spriteBatch)`, device pixels.
    pub list_clip: ClipRect,
    /// `Shortcuts.FANCYUI_HIGHEST_INDEX` as the call starts.
    pub fancyui_highest_index: i32,
}

/// What `SetupGamepadPoints` changes outside the points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlsLayoutOut {
    /// `Shortcuts.BackButtonCommand` (4).
    pub back_button_command: i32,
    /// `Shortcuts.FANCYUI_HIGHEST_INDEX` after the call (the last list point written, or the value given).
    pub fancyui_highest_index: i32,
    /// `ChangePoint(target)` of the `ForceMoveTo` step, when there was a pending move.
    pub change_point: Option<i32>,
}

/// The screen's own state: `UIManageControls.ForceMoveTo` (`-1` when nothing is pending).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlsPageState {
    pub force_move_to: i32,
}

impl Default for ControlsPageState {
    fn default() -> Self {
        ControlsPageState { force_move_to: -1 }
    }
}

impl ControlsPageState {
    /// Takes the `ForceMoveTo` the input layer emits when the rebinding lock ends (`PlayerInput.cs` 889-892), the only
    /// effect this screen reads; other effects are for other owners.
    pub fn apply_effect(&mut self, effect: &InputEffect) {
        if let InputEffect::ForceMoveTo(point) = effect {
            self.force_move_to = *point;
        }
    }
}

/// `UILinkPoint.Unlink()` on `Points[id]`, then `SetPosition(id, position)`: the order the screen uses for each list point.
fn unlink_and_place(store: &mut dyn PointStore, ctx: &PointCtx, id: i32, position: (f32, f32)) {
    pt_mut(store, id).unlink();
    set_position(store, ctx, id, position);
}

/// `SetupGamepadPoints(spriteBatch)` (UIManageControls.cs 961-1098): the layout of one frame. Writes the seven button points
/// (3000-3006), the list's points (from 3007, in snap order, culled to the list's clip and sorted by `Id`), then performs
/// the pending `ForceMoveTo` (clamped to 3000 and the highest point) and clears it.
pub fn setup_gamepad_points(store: &mut dyn PointStore, ctx: &PointCtx, input: &ControlsLayoutIn, state: &mut ControlsPageState) -> ControlsLayoutOut {
    let num = FIRST_POINT;
    let b = input.buttons;
    set_position(store, ctx, 3000, b.back);
    set_position(store, ctx, 3001, b.keyboard);
    set_position(store, ctx, 3002, b.gamepad);
    set_position(store, ctx, 3003, b.profile);
    set_position(store, ctx, 3004, b.vs1);
    set_position(store, ctx, 3005, b.vs2);
    set_position(store, ctx, 3006, b.style);

    // The button links (cs 971-1005). Every button goes down to the first list point; unlinked ones keep their ends.
    let down = num + 7;
    pt_mut(store, 3000).unlink();
    pt_mut(store, 3000).up = down;
    pt_mut(store, 3001).unlink();
    pt_mut(store, 3001).right = 3002;
    pt_mut(store, 3001).down = down;
    pt_mut(store, 3002).unlink();
    pt_mut(store, 3002).left = 3001;
    pt_mut(store, 3002).right = 3004;
    pt_mut(store, 3002).down = down;
    pt_mut(store, 3004).unlink();
    pt_mut(store, 3004).left = 3002;
    pt_mut(store, 3004).right = 3005;
    pt_mut(store, 3004).down = down;
    pt_mut(store, 3005).unlink();
    pt_mut(store, 3005).left = 3004;
    pt_mut(store, 3005).right = 3006;
    pt_mut(store, 3005).down = down;
    pt_mut(store, 3006).unlink();
    pt_mut(store, 3006).left = 3005;
    pt_mut(store, 3006).right = 3003;
    pt_mut(store, 3006).down = down;
    pt_mut(store, 3003).unlink();
    pt_mut(store, 3003).left = 3006;
    pt_mut(store, 3003).down = down;

    // The list's snap points: culled to the clip (`CullPointsOutOfElementArea` semantics, both edges inclusive), sorted by Id.
    let mut snaps: Vec<ElementPoint> = input.list_snaps.to_vec();
    cull_points_out_of_element_area(&mut snaps, input.list_clip, ctx.ui_scale);
    snaps.sort_by_key(|p| p.id);

    let len = snaps.len();
    let mut highest = input.fancyui_highest_index;
    let mut n = 0usize;
    while n < len {
        let key = num + 7 + n as i32;
        if snaps[n].name == "Thin" {
            // The first of a pair (cs 1002-1034).
            unlink_and_place(store, ctx, key, snaps[n].position);
            pt_mut(store, key).right = key + 1;
            // `num3 < snapPoints.Count - 2` as signed arithmetic (the count may be below 2).
            let has_two_after = (n as isize) < len as isize - 2;
            pt_mut(store, key).down = if has_two_after { key + 2 } else { num };
            let up = if n < 2 {
                FIRST_ROW_UP
            } else if snaps[n - 1].name == "Wide" {
                key - 1
            } else {
                key - 2
            };
            pt_mut(store, key).up = up;
            pt_mut(store, num).up = key;
            highest = key;
            // The C# `num3++` inside the branch: the partner is the next snap point.
            n += 1;
            if n < len {
                // The second of the pair (cs 1035-1055).
                let key = num + 7 + n as i32;
                unlink_and_place(store, ctx, key, snaps[n].position);
                pt_mut(store, key).left = key - 1;
                let last = n as isize >= len as isize - 1;
                let down_target = if last {
                    num
                } else if snaps[n + 1].name == "Wide" {
                    key + 1
                } else {
                    key + 2
                };
                pt_mut(store, key).down = down_target;
                pt_mut(store, key).up = if n < 2 { FIRST_ROW_UP } else { key - 2 };
                highest = key;
            }
        } else {
            // A `Wide` point, or any other name (cs 1057-1090).
            unlink_and_place(store, ctx, key, snaps[n].position);
            let has_next = (n as isize) < len as isize - 1;
            pt_mut(store, key).down = if has_next { key + 1 } else { num };
            let up = if n < 1 {
                FIRST_ROW_UP
            } else if snaps[n - 1].name == "Wide" {
                key - 1
            } else {
                key - 2
            };
            pt_mut(store, key).up = up;
            highest = key;
            pt_mut(store, num).up = key;
        }
        n += 1;
    }

    // `ForceMoveTo` (cs 1092-1096): clamped to [3000, FANCYUI_HIGHEST_INDEX]; C# `MathHelper.Clamp` checks the lower bound
    // first, so an upper bound below the lower bound gives the upper bound for values above it.
    let change_point = if state.force_move_to != -1 {
        let v = state.force_move_to;
        let target = if v < num {
            num
        } else if v > highest {
            highest
        } else {
            v
        };
        state.force_move_to = -1;
        Some(target)
    } else {
        None
    };

    ControlsLayoutOut { back_button_command: BACK_BUTTON_COMMAND, fancyui_highest_index: highest, change_point }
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

    fn buttons() -> ControlsButtons {
        ControlsButtons {
            back: (10.0, 10.0),
            keyboard: (20.0, 10.0),
            gamepad: (30.0, 10.0),
            profile: (40.0, 10.0),
            vs1: (50.0, 10.0),
            vs2: (60.0, 10.0),
            style: (70.0, 10.0),
        }
    }

    fn wide(id: i32, x: f32, y: f32) -> ElementPoint {
        ElementPoint::new("Wide", id, (x, y))
    }

    fn thin(id: i32, x: f32, y: f32) -> ElementPoint {
        ElementPoint::new("Thin", id, (x, y))
    }

    fn big_clip() -> ClipRect {
        ClipRect { x: 0, y: 0, width: 1000, height: 1000 }
    }

    fn run(snaps: &[ElementPoint], clip: ClipRect, state: &mut ControlsPageState, highest: i32, scale: f32) -> (MapStore, ControlsLayoutOut) {
        let mut s = store();
        let mut c = ctx();
        c.ui_scale = scale;
        let input = ControlsLayoutIn { buttons: buttons(), list_snaps: snaps, list_clip: clip, fancyui_highest_index: highest };
        let out = setup_gamepad_points(&mut s, &c, &input, state);
        (s, out)
    }

    #[test]
    fn slider_ids_and_the_missing_1006() {
        let ids: Vec<i32> = [
            ManageSlider::TriggersDeadzone,
            ManageSlider::InterfaceDeadzoneX,
            ManageSlider::LeftThumbstickDeadzoneX,
            ManageSlider::LeftThumbstickDeadzoneY,
            ManageSlider::RightThumbstickDeadzoneX,
            ManageSlider::RightThumbstickDeadzoneY,
            ManageSlider::HotbarRadialHold,
            ManageSlider::InventoryMoveCd,
        ]
        .iter()
        .map(|s| s.id())
        .collect();
        assert_eq!(ids, vec![1000, 1001, 1002, 1003, 1004, 1005, 1007, 1008]);
        assert_eq!(ManageSlider::from_id(1006), None);
        assert_eq!(ManageSlider::from_id(1007), Some(ManageSlider::HotbarRadialHold));
    }

    #[test]
    fn buttons_link_as_cs_971_to_1005() {
        // Empty list: only the buttons and the first list point (3007) are written by the button rules.
        let mut state = ControlsPageState::default();
        let (s, out) = run(&[], big_clip(), &mut state, 1, 1.0);
        assert_eq!(out.fancyui_highest_index, 1, "no list point: the highest index is the given one");
        assert_eq!(at(&s, 3000).up, 3007);
        assert_eq!(at(&s, 3000).down, END_DOWN, "unlinked back button keeps its down end");
        assert_eq!((at(&s, 3001).right, at(&s, 3001).down), (3002, 3007));
        assert_eq!((at(&s, 3002).left, at(&s, 3002).right, at(&s, 3002).down), (3001, 3004, 3007));
        assert_eq!((at(&s, 3004).left, at(&s, 3004).right, at(&s, 3004).down), (3002, 3005, 3007));
        assert_eq!((at(&s, 3005).left, at(&s, 3005).right, at(&s, 3005).down), (3004, 3006, 3007));
        assert_eq!((at(&s, 3006).left, at(&s, 3006).right, at(&s, 3006).down), (3005, 3003, 3007));
        assert_eq!((at(&s, 3003).left, at(&s, 3003).right, at(&s, 3003).down), (3006, END_RIGHT, 3007));
        assert_eq!(out.back_button_command, 4);
    }

    #[test]
    fn button_positions_scale_with_the_ui() {
        let mut state = ControlsPageState::default();
        let (s, _) = run(&[], big_clip(), &mut state, 1, 2.0);
        assert_eq!(at(&s, 3000).position, (20.0, 20.0));
        assert_eq!(at(&s, 3006).position, (140.0, 20.0));
    }

    #[test]
    fn wide_points_link_down_and_up_in_order() {
        // Fixture A: [Wide 0, Wide 1, Thin 2] (cs 1057-1090 for the Wides, 1002-1034 for the lone Thin at the end).
        let snaps = [wide(0, 100.0, 100.0), wide(1, 100.0, 200.0), thin(2, 300.0, 100.0)];
        let mut state = ControlsPageState::default();
        let (s, out) = run(&snaps, big_clip(), &mut state, 1, 1.0);
        // 3007 (Wide 0): n = 0, down 3008, up is the first row (3001).
        assert_eq!((at(&s, 3007).down, at(&s, 3007).up), (3008, 3001));
        // 3008 (Wide 1): down 3009, up 3007 (the previous point is Wide).
        assert_eq!((at(&s, 3008).down, at(&s, 3008).up), (3009, 3007));
        // 3009 (Thin 2, lone): right 3010 (the next id), down the back button (no second point after it), up 3008 (Wide).
        assert_eq!(at(&s, 3009).right, 3010);
        assert_eq!((at(&s, 3009).down, at(&s, 3009).up), (3000, 3008));
        assert_eq!(at(&s, 3009).left, END_LEFT, "the lone Thin keeps its left end");
        // The back button goes up to the last point written, and the highest index is that point.
        assert_eq!(at(&s, 3000).up, 3009);
        assert_eq!(out.fancyui_highest_index, 3009);
        assert_eq!(at(&s, 3007).position, (100.0, 100.0));
    }

    #[test]
    fn thin_pair_consumes_two_snaps_and_links_the_pair() {
        // Fixture B: [Thin 0, Thin 1, Wide 2, Thin 3]. The first Thin takes snap 1 as its partner (n += 1 in the branch).
        let snaps = [thin(0, 10.0, 10.0), thin(1, 20.0, 10.0), wide(2, 30.0, 10.0), thin(3, 40.0, 10.0)];
        let mut state = ControlsPageState::default();
        let (s, out) = run(&snaps, big_clip(), &mut state, 1, 1.0);
        // 3007 (Thin 0, first of the pair): right 3008, down 3009 (two after: n = 0 < 4 - 2), up = first row 3001.
        assert_eq!((at(&s, 3007).right, at(&s, 3007).down, at(&s, 3007).up), (3008, 3009, 3001));
        assert_eq!(at(&s, 3007).left, END_LEFT);
        // 3008 (Thin 1, the partner): left 3007, down 3009 (snap 2 is Wide, so key + 1), up 3001 (n < 2).
        assert_eq!((at(&s, 3008).left, at(&s, 3008).down, at(&s, 3008).up), (3007, 3009, 3001));
        assert_eq!(at(&s, 3008).right, END_RIGHT);
        // 3009 (Wide 2): down 3010 (not last), up 3007 (the previous point, Thin 1, so key - 2).
        assert_eq!((at(&s, 3009).down, at(&s, 3009).up), (3010, 3007));
        // 3010 (Thin 3, last): right 3011, down = back button (n = 3 is not below 4 - 2), up 3009 (Wide before it).
        assert_eq!((at(&s, 3010).right, at(&s, 3010).down, at(&s, 3010).up), (3011, 3000, 3009));
        assert_eq!(at(&s, 3000).up, 3010, "the back button's up is the last point of the loop");
        assert_eq!(out.fancyui_highest_index, 3010);
    }

    #[test]
    fn culling_drops_points_outside_the_clip_and_the_ids_do_not_shift_by_rank() {
        // Snap 2 is outside (its y is 500, clip height 200); the list is culled before the ids are assigned.
        let snaps = [wide(0, 10.0, 10.0), wide(1, 10.0, 20.0), wide(2, 10.0, 500.0)];
        let clip = ClipRect { x: 0, y: 0, width: 100, height: 200 };
        let mut state = ControlsPageState::default();
        let (s, out) = run(&snaps, clip, &mut state, 1, 1.0);
        assert_eq!(out.fancyui_highest_index, 3008, "two points: 3007 and 3008");
        assert_eq!(at(&s, 3008).down, 3000, "the last point goes down to the back button");
        assert_eq!(at(&s, 3009).position, (0.0, 0.0), "no point 3009 is written");
    }

    #[test]
    fn culling_keeps_both_edges() {
        let snaps = [wide(0, 0.0, 0.0), wide(1, 100.0, 200.0)];
        let clip = ClipRect { x: 0, y: 0, width: 100, height: 200 };
        let mut state = ControlsPageState::default();
        let (_s, out) = run(&snaps, clip, &mut state, 1, 1.0);
        assert_eq!(out.fancyui_highest_index, 3008, "both edges are inside");
    }

    #[test]
    fn force_move_is_taken_once_and_clamped() {
        // Fixture B again: highest is 3010.
        let snaps = [thin(0, 10.0, 10.0), thin(1, 20.0, 10.0), wide(2, 30.0, 10.0), thin(3, 40.0, 10.0)];
        let mut state = ControlsPageState::default();
        state.apply_effect(&InputEffect::ForceMoveTo(3008));
        assert_eq!(state.force_move_to, 3008);
        let (_s, out) = run(&snaps, big_clip(), &mut state, 1, 1.0);
        assert_eq!(out.change_point, Some(3008));
        assert_eq!(state.force_move_to, -1, "cleared after the layout");

        let mut state = ControlsPageState { force_move_to: 3500 };
        let (_s, out) = run(&snaps, big_clip(), &mut state, 1, 1.0);
        assert_eq!(out.change_point, Some(3010), "above the highest point: the highest");

        let mut state = ControlsPageState { force_move_to: 2000 };
        let (_s, out) = run(&snaps, big_clip(), &mut state, 1, 1.0);
        assert_eq!(out.change_point, Some(3000), "below the first point: 3000");

        let mut state = ControlsPageState { force_move_to: -1 };
        let (_s, out) = run(&snaps, big_clip(), &mut state, 1, 1.0);
        assert_eq!(out.change_point, None, "nothing pending");
    }

    #[test]
    fn force_move_with_no_points_clamps_to_the_given_highest_as_csharp() {
        // No list points and a highest index of 1: Clamp(v, 3000, 1) gives 3000 for v < 3000, and 1 above 3000.
        let mut state = ControlsPageState { force_move_to: 3005 };
        let (_s, out) = run(&[], big_clip(), &mut state, 1, 1.0);
        assert_eq!(out.change_point, Some(1));
    }

    #[test]
    fn rebinding_lock_effect_is_the_only_effect_the_screen_takes() {
        let mut state = ControlsPageState::default();
        state.apply_effect(&InputEffect::ActionableInput);
        assert_eq!(state.force_move_to, -1);
        state.apply_effect(&InputEffect::ForceMoveTo(3005));
        assert_eq!(state.force_move_to, 3005);
    }

    // ----- the slider gamepad Funcs -----

    /// Twenty stick values, both signs, the dead zone edges and the ends.
    const STICKS: [f32; 20] = [-1.0, -0.9, -0.8, -0.7, -0.6, -0.5, -0.4, -0.3, -0.25, -0.2, 0.0, 0.2, 0.25, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 1.0];

    /// An independent restatement of the slider rule for the test: the stick past the dead zone moves the normalised value by
    /// `sensitivity / 60 * (|x| - dead) / (1 - dead)` with the sign of the stick, then the value is clamped to [0, 1].
    fn expected(current: f32, min: f32, max: f32, stick: f32, dead: f32, sens: f32) -> f32 {
        let step = if stick.abs() <= dead { 0.0 } else { stick.signum() * (sens / 60.0) * (stick.abs() - dead) / (1.0 - dead) };
        let n = ((current - min) / (max - min) + step).clamp(0.0, 1.0);
        n * (max - min) + min
    }

    fn profile(dead: f32) -> PlayerInputProfile {
        let mut p = PlayerInputProfile::new("test");
        p.interface_deadzone_x = dead;
        p
    }

    #[test]
    fn each_deadzone_row_writes_its_own_field_over_twenty_sticks() {
        for stick in STICKS {
            let dead = 0.2;
            // sp3: the triggers, dead zone from InterfaceDeadzoneX, sensitivity 0.35, range [0, 0.95].
            let mut p = profile(dead);
            p.triggers_deadzone = 0.5;
            let mut cd = 0;
            slider_gamepad_action(ManageSlider::TriggersDeadzone, &mut p, &mut cd, stick);
            assert!((p.triggers_deadzone - expected(0.5, 0.0, 0.95, stick, dead, 0.35)).abs() < 1e-6, "sp3 at {stick}");
            assert_eq!(p.interface_deadzone_x, dead, "sp3 touches only its field");

            // sp4: InterfaceDeadzoneX itself, dead zone 0.35 and sensitivity 0.35 whatever the profile says.
            let mut p = profile(0.7);
            slider_gamepad_action(ManageSlider::InterfaceDeadzoneX, &mut p, &mut cd, stick);
            assert!((p.interface_deadzone_x - expected(0.7, 0.0, 0.95, stick, 0.35, 0.35)).abs() < 1e-6, "sp4 at {stick}");

            // sp5 to sp8: the four thumbstick deadzones, dead zone from InterfaceDeadzoneX, sensitivity 0.35.
            type Get = fn(&PlayerInputProfile) -> f32;
            type Set = fn(&mut PlayerInputProfile, f32);
            let rows: [(ManageSlider, Get, Set); 4] = [
                (ManageSlider::LeftThumbstickDeadzoneX, |p| p.left_thumbstick_deadzone_x, |p, v| p.left_thumbstick_deadzone_x = v),
                (ManageSlider::LeftThumbstickDeadzoneY, |p| p.left_thumbstick_deadzone_y, |p, v| p.left_thumbstick_deadzone_y = v),
                (ManageSlider::RightThumbstickDeadzoneX, |p| p.right_thumbstick_deadzone_x, |p, v| p.right_thumbstick_deadzone_x = v),
                (ManageSlider::RightThumbstickDeadzoneY, |p| p.right_thumbstick_deadzone_y, |p, v| p.right_thumbstick_deadzone_y = v),
            ];
            for (row, get, set) in rows {
                let mut p = profile(dead);
                set(&mut p, 0.3);
                slider_gamepad_action(row, &mut p, &mut cd, stick);
                assert!((get(&p) - expected(0.3, 0.0, 0.95, stick, dead, 0.35)).abs() < 1e-6, "{row:?} at {stick}");
            }
        }
    }

    #[test]
    fn hotbar_row_steps_of_one_301_and_the_minus_one_end() {
        // The start is -1 (1.0). Sensitivity 0.5 over the dead zone 0.2: a full stick to the left is -0.5/60 of the range.
        let mut p = profile(0.2);
        p.hotbar_radial_hold_time_required = -1;
        let mut cd = 0;
        slider_gamepad_action(ManageSlider::HotbarRadialHold, &mut p, &mut cd, 1.0);
        assert_eq!(p.hotbar_radial_hold_time_required, -1, "1.0 stays at the off end");
        slider_gamepad_action(ManageSlider::HotbarRadialHold, &mut p, &mut cd, -1.0);
        assert_eq!(p.hotbar_radial_hold_time_required, 298, "(int)(0.9916667 * 301) = 298");
        // Each stick value against the restatement, from the value 150 (about 0.5).
        for stick in STICKS {
            let mut p = profile(0.2);
            p.hotbar_radial_hold_time_required = 150;
            slider_gamepad_action(ManageSlider::HotbarRadialHold, &mut p, &mut cd, stick);
            let want = expected(150.0 / 301.0, 0.0, 1.0, stick, 0.2, 0.5);
            let got = p.hotbar_radial_hold_time_required;
            assert_eq!(got, (want * 301.0) as i32, "hotbar at {stick}");
        }
    }

    #[test]
    fn inventory_row_moves_by_one_with_a_cooldown_of_eight() {
        let mut cd = 0;
        // Value 8: lerp 0.5. A full stick to the right moves it by 0.5/60 of the range, which is past the rounding, so +1.
        let mut p = profile(0.2);
        p.inventory_move_cd = 8;
        slider_gamepad_action(ManageSlider::InventoryMoveCd, &mut p, &mut cd, 1.0);
        assert_eq!((p.inventory_move_cd, cd), (9, 8));
        // The cooldown counts down while it is not zero, and no move happens until it is zero.
        slider_gamepad_action(ManageSlider::InventoryMoveCd, &mut p, &mut cd, 1.0);
        assert_eq!((p.inventory_move_cd, cd), (9, 7));
        let mut cd = 3;
        slider_gamepad_action(ManageSlider::InventoryMoveCd, &mut p, &mut cd, 1.0);
        assert_eq!((p.inventory_move_cd, cd), (9, 2), "counting down, no move");
        // A stick inside the dead zone changes nothing (cooldown is 0 here).
        let mut cd = 0;
        slider_gamepad_action(ManageSlider::InventoryMoveCd, &mut p, &mut cd, 0.1);
        assert_eq!((p.inventory_move_cd, cd), (9, 0));
        // Pushed left from 8: the sign is -1.
        let mut p = profile(0.2);
        p.inventory_move_cd = 8;
        slider_gamepad_action(ManageSlider::InventoryMoveCd, &mut p, &mut cd, -0.5);
        assert_eq!((p.inventory_move_cd, cd), (7, 8));
        // At the top (12) a push to the right is no change, so the cooldown is not set.
        let mut p = profile(0.2);
        p.inventory_move_cd = 12;
        let mut cd = 0;
        slider_gamepad_action(ManageSlider::InventoryMoveCd, &mut p, &mut cd, 1.0);
        assert_eq!((p.inventory_move_cd, cd), (12, 0));
    }

    #[test]
    fn inventory_row_values_over_twenty_sticks() {
        for stick in STICKS {
            let mut p = profile(0.2);
            p.inventory_move_cd = 8;
            let mut cd = 0;
            slider_gamepad_action(ManageSlider::InventoryMoveCd, &mut p, &mut cd, stick);
            let lerp = 0.5f32;
            let want = expected(lerp, 0.0, 1.0, stick, 0.2, 0.5);
            if want != lerp {
                assert_eq!(cd, 8, "moved at {stick}");
                let step = if want > lerp { 1 } else { -1 };
                assert_eq!(p.inventory_move_cd, 8 + step, "step at {stick}");
            } else {
                assert_eq!((p.inventory_move_cd, cd), (8, 0), "no move at {stick}");
            }
        }
    }

    #[test]
    fn lerp_helper_matches_utils() {
        assert_eq!(get_lerp_value_clamped(4.0, 12.0, 2.0), 0.0);
        assert_eq!(get_lerp_value_clamped(4.0, 12.0, 20.0), 1.0);
        assert_eq!(get_lerp_value_clamped(4.0, 12.0, 8.0), 0.5);
    }

    #[test]
    fn end_constants_are_the_unlink_values() {
        assert_eq!((END_LEFT, END_RIGHT, END_UP, END_DOWN), (-3, -4, -1, -2));
    }
}
