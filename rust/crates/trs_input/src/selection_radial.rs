//! `Player.SelectionRadial` (Player.cs 553-746) and the radial opacity rule of `ItemSlot` (ItemSlot.cs 3830, 3867), plus the
//! values the built layer 34 (`trs_ui::radial_hotbars`, `RadialInput`) reads from the radials (plan 71, 9a8).
//!
//! Three radials live on the local player: `DpadRadial` (Dpad4, 4 slots bound by the dpad), `CircularRadial` (10 slots,
//! the thumbstick wheel with the right-stick-then-left-stick fallback) and `QuicksRadial` (4 quick actions). Each one
//! keeps `_SelectedBinding` (the selected radial slot, -1 for none) and `Bindings` (the item slot per radial slot, -1
//! for none). The per-tick order (`Player.cs` 25290-25369) is in `hotbar_controls.rs`.
//!
//! Inputs are the same triggers as vanilla (`PlayerInput.Triggers.Current` and `JustPressed` / `JustReleased`) and the
//! two processed thumbstick vectors (`PlayerInput.GamepadThumbstickRight` / `Left`, as `(f32, f32)` (XNA `Vector2`)).
//! The `Player` fields and `PlayerInput` statics are not read here.
//!
//! Float semantics follow XNA/Terraria: `f32` throughout, `RotatedBy` takes its angle as a double and computes the
//! cosine and sine in double before the cast (Utils.cs 1752), `ToRotation` is `(float)Math.Atan2` (Utils.cs 1729),
//! and `Vector2.Length` is `(float)Math.Sqrt(x*x + y*y)`.

use crate::triggers::{TriggersPack, TriggersSet};

/// `SelectionRadial.SelectionMode` (Player.cs 555-560).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    Dpad4,
    RadialCircular,
    RadialQuicks,
}

/// `Player.SelectionRadial`: `_SelectedBinding`, `RadialCount`, `Bindings`, `Mode`.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionRadial {
    pub mode: SelectionMode,
    pub radial_count: i32,
    pub bindings: Vec<i32>,
    selected_binding: i32,
}

/// The three radials of the local player (`Player.DpadRadial`, `CircularRadial`, `QuicksRadial`, Player.cs 783-787).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerRadials {
    pub dpad4: SelectionRadial,
    pub circular: SelectionRadial,
    pub quicks: SelectionRadial,
}

impl Default for PlayerRadials {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerRadials {
    pub fn new() -> Self {
        PlayerRadials {
            dpad4: SelectionRadial::new(SelectionMode::Dpad4),
            circular: SelectionRadial::new(SelectionMode::RadialCircular),
            quicks: SelectionRadial::new(SelectionMode::RadialQuicks),
        }
    }
}

/// The two processed thumbstick vectors of `PlayerInput` for the tick (`GamepadThumbstickRight`, `GamepadThumbstickLeft`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thumbsticks {
    pub left: (f32, f32),
    pub right: (f32, f32),
}

/// `Vector2.Length()`: `(float)Math.Sqrt(X*X + Y*Y)`.
fn length(v: (f32, f32)) -> f32 {
    (v.0 * v.0 + v.1 * v.1).sqrt()
}

/// `Vector2.RotatedBy(radians)` with the centre at zero (Utils.cs 1752): the cosine and sine are taken in double, cast to
/// float, then `x*c - y*s`, `x*s + y*c`.
fn rotated_by(v: (f32, f32), radians: f32) -> (f32, f32) {
    let c = radians as f64;
    let num = c.cos() as f32;
    let num2 = c.sin() as f32;
    (v.0 * num - v.1 * num2, v.0 * num2 + v.1 * num)
}

/// `Vector2.ToRotation()`: `(float)Math.Atan2(Y, X)` (Utils.cs 1729).
fn to_rotation(v: (f32, f32)) -> f32 {
    (v.1 as f64).atan2(v.0 as f64) as f32
}

impl SelectionRadial {
    /// `SelectionRadial(mode)` (Player.cs 584-604): 4, 10 or 4 slots, all -1.
    pub fn new(mode: SelectionMode) -> Self {
        let radial_count = match mode {
            SelectionMode::Dpad4 => 4,
            SelectionMode::RadialCircular => 10,
            SelectionMode::RadialQuicks => 4,
        };
        SelectionRadial {
            mode,
            radial_count,
            bindings: vec![-1; radial_count as usize],
            selected_binding: -1,
        }
    }

    /// `SelectedBinding` (Player.cs 580).
    pub fn selected_binding(&self) -> i32 {
        self.selected_binding
    }

    /// `SelectedItem` (Player.cs 582-592): -1 when nothing is selected, else `Bindings[_SelectedBinding]` (which can be -1).
    pub fn selected_item(&self) -> i32 {
        if self.selected_binding == -1 {
            return -1;
        }
        self.bindings[self.selected_binding as usize]
    }

    /// `Update()` (Player.cs 606-678).
    ///
    /// Dpad4: each `JustPressed.DpadRadial1..4` selects radial slot 0..3 (toggling, through `change_selection`).
    /// Circular and quicks: every binding is set to its own index (606-615, so the bindings are rewritten each tick); the
    /// selection then moves only while the radial's trigger is held (`RadialHotbar` for circular, `RadialQuickbar` for
    /// quicks, `Current`), using the right thumbstick (or the left when the right one is at rest). The slot index is
    /// `(int)((ToRotation + PI) / (2PI / count))` after rotating by `-PI/2 + PI/count` (half a slot).
    pub fn update(&mut self, triggers: &TriggersPack, sticks: Thumbsticks) {
        match self.mode {
            SelectionMode::Dpad4 => {
                let jp = &triggers.just_pressed;
                if jp.dpad_radial1() {
                    self.change_selection(0);
                }
                if jp.dpad_radial2() {
                    self.change_selection(1);
                }
                if jp.dpad_radial3() {
                    self.change_selection(2);
                }
                if jp.dpad_radial4() {
                    self.change_selection(3);
                }
            }
            SelectionMode::RadialCircular | SelectionMode::RadialQuicks => {
                for i in 0..self.radial_count {
                    self.bindings[i as usize] = i;
                }
                let cur = &triggers.current;
                let held = match self.mode {
                    SelectionMode::RadialCircular => cur.radial_hotbar(),
                    _ => cur.radial_quickbar(),
                };
                if !held {
                    return;
                }
                let flag = self.mode == SelectionMode::RadialCircular;
                let count = self.radial_count as f32;
                let num = std::f32::consts::PI * 2.0 / count / 2.0;
                let mut vector = rotated_by(sticks.right, -std::f32::consts::PI / 2.0 + num);
                if length(vector) == 0.0 {
                    vector = rotated_by(sticks.left, -std::f32::consts::PI / 2.0 + num);
                }
                let mut num2: i32 = -1;
                if length(vector) > 0.3 {
                    num2 = ((to_rotation(vector) + std::f32::consts::PI) / (std::f32::consts::PI * 2.0 / count)) as i32;
                    if num2 >= self.radial_count {
                        num2 -= self.radial_count;
                    }
                }
                let vector_is_zero = vector.0 == 0.0 && vector.1 == 0.0;
                if (num2 != -1 || !flag) && self.selected_binding != num2 && (num2 != -1 || vector_is_zero) {
                    self.change_selection(num2);
                }
            }
        }
    }

    /// `ChangeBinding(itemSlot)` (Player.cs 680-697): Dpad4 only, for item slots 0..49; each `JustPressed.DpadRadial1..4`
    /// binds the item slot to that radial slot.
    pub fn change_binding(&mut self, item_slot: i32, triggers: &TriggersPack) {
        if (0..50).contains(&item_slot) && self.mode == SelectionMode::Dpad4 {
            let jp = &triggers.just_pressed;
            if jp.dpad_radial1() {
                self.bind(item_slot, 0);
            }
            if jp.dpad_radial2() {
                self.bind(item_slot, 1);
            }
            if jp.dpad_radial3() {
                self.bind(item_slot, 2);
            }
            if jp.dpad_radial4() {
                self.bind(item_slot, 3);
            }
        }
    }

    /// `ChangeSelection(to)` (Player.cs 699-708): selecting the selected slot again clears the selection.
    pub fn change_selection(&mut self, to: i32) {
        if self.selected_binding == to {
            self.selected_binding = -1;
        } else {
            self.selected_binding = to;
        }
    }

    /// `Bind(itemslot, radialslot)` (Player.cs 710-724).
    fn bind(&mut self, itemslot: i32, radialslot: i32) {
        self.change_selection(-1);
        let r = radialslot as usize;
        if self.bindings[r] == itemslot {
            self.bindings[r] = -1;
            return;
        }
        for i in 0..self.radial_count as usize {
            if self.bindings[i] == itemslot {
                self.bindings[i] = -1;
            }
        }
        self.bindings[r] = itemslot;
    }

    /// `GetDrawMode(itemslot)` (Player.cs 726-733): 2 for the selected binding's item, 1 for any other bound slot, else 0.
    pub fn draw_mode(&self, itemslot: i32) -> i32 {
        if self.selected_binding != -1 && self.bindings[self.selected_binding as usize] == itemslot {
            return 2;
        }
        if self.bindings.iter().take(self.radial_count as usize).any(|&b| b == itemslot) {
            return 1;
        }
        0
    }

    /// `CopyTo(that)` (Player.cs 735-745): copies the selection, mode, count and bindings.
    pub fn copy_to(&self, that: &mut SelectionRadial) {
        that.selected_binding = self.selected_binding;
        that.mode = self.mode;
        that.radial_count = self.radial_count;
        that.bindings = self.bindings[..self.radial_count as usize].to_vec();
    }
}

/// `ItemSlot.CircularRadialOpacity` / `QuicksRadialOpacity` step (ItemSlot.cs 3830 and 3867):
/// `MathHelper.Clamp(opacity + (held ? 0.25f : -0.15f), 0f, 1f)`, where `held` is `UsingGamepad && Triggers.Current.RadialHotbar`
/// (or `RadialQuickbar`). The caller keeps the value between ticks. `trs_ui::radial_hotbars::opacity_step` has the same rule;
/// the wiring must use one of them, not both with different inputs.
pub fn radial_opacity_step(opacity: f32, held: bool) -> f32 {
    let v = opacity + if held { 0.25 } else { -0.15 };
    if v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

/// The values of `DrawInterface_32_GamepadRadialHotbars` that come from the radials and the triggers: the fields of
/// `trs_ui::radial_hotbars::RadialInput` that this crate owns (`using_gamepad`, the two trigger flags, `circular`,
/// `quicks`). The caller adds the rest (`screen`, `mouse_text_color`, `inventory`, `quick_heal`, `quick_mana`).
#[derive(Clone, Debug, PartialEq)]
pub struct RadialLayerValues {
    pub using_gamepad: bool,
    pub radial_hotbar_trigger: bool,
    pub radial_quickbar_trigger: bool,
    pub circular: SelectionRadial,
    pub quicks: SelectionRadial,
}

/// Builds the layer 34 values from the triggers (`Current.RadialHotbar`, `Current.RadialQuickbar`) and the radials.
pub fn radial_layer_values(using_gamepad: bool, current: &TriggersSet, radials: &PlayerRadials) -> RadialLayerValues {
    RadialLayerValues {
        using_gamepad,
        radial_hotbar_trigger: current.radial_hotbar(),
        radial_quickbar_trigger: current.radial_quickbar(),
        circular: radials.circular.clone(),
        quicks: radials.quicks.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack() -> TriggersPack {
        let mut p = TriggersPack::new();
        p.initialize();
        p
    }

    fn none() -> Thumbsticks {
        Thumbsticks::default()
    }

    /// Right stick straight up (0, -1): the slot is 0 for the circular radial (10 slots) and for quicks (4 slots).
    fn up() -> Thumbsticks {
        Thumbsticks { left: (0.0, 0.0), right: (0.0, -1.0) }
    }

    /// Right stick straight down (0, 1): slot 5 of 10 (circular) and slot 2 of 4 (quicks), worked by hand below.
    fn down() -> Thumbsticks {
        Thumbsticks { left: (0.0, 0.0), right: (0.0, 1.0) }
    }

    #[test]
    fn sizes_and_empty_bindings_per_mode() {
        let d = SelectionRadial::new(SelectionMode::Dpad4);
        let c = SelectionRadial::new(SelectionMode::RadialCircular);
        let q = SelectionRadial::new(SelectionMode::RadialQuicks);
        assert_eq!((d.radial_count, c.radial_count, q.radial_count), (4, 10, 4));
        assert_eq!(c.bindings, vec![-1; 10]);
        assert_eq!(d.selected_binding(), -1);
        assert_eq!(d.selected_item(), -1);
    }

    #[test]
    fn change_selection_toggles_and_clears() {
        let mut d = SelectionRadial::new(SelectionMode::Dpad4);
        d.change_selection(2);
        assert_eq!(d.selected_binding(), 2);
        d.change_selection(2); // Player.cs 701-705: same slot again clears
        assert_eq!(d.selected_binding(), -1);
        d.change_selection(0);
        d.change_selection(-1); // a different value (-1) sets -1
        assert_eq!(d.selected_binding(), -1);
    }

    #[test]
    fn dpad4_selects_on_just_pressed_and_reads_the_binding() {
        let mut d = SelectionRadial::new(SelectionMode::Dpad4);
        d.bindings[2] = 17;
        let mut p = pack();
        p.just_pressed.set_key_bool("DpadRadial3", true);
        d.update(&p, none());
        assert_eq!(d.selected_binding(), 2);
        assert_eq!(d.selected_item(), 17);
        // Held (Current) is not enough: only JustPressed selects.
        let mut q = pack();
        q.current.set_key_bool("DpadRadial1", true);
        d.update(&q, none());
        assert_eq!(d.selected_binding(), 2);
    }

    #[test]
    fn change_binding_binds_moves_and_unbinds_in_dpad4_only() {
        let mut d = SelectionRadial::new(SelectionMode::Dpad4);
        let mut p = pack();
        p.just_pressed.set_key_bool("DpadRadial2", true);
        d.change_binding(7, &p);
        assert_eq!(d.bindings, vec![-1, 7, -1, -1]);
        d.change_binding(7, &p); // same radial slot again: unbound (Player.cs 710-716)
        assert_eq!(d.bindings, vec![-1, -1, -1, -1]);
        // bind to 0, then to 1: the item leaves slot 0 (Player.cs 718-722)
        let mut p1 = pack();
        p1.just_pressed.set_key_bool("DpadRadial1", true);
        d.change_binding(7, &p1);
        d.change_binding(7, &p);
        assert_eq!(d.bindings, vec![-1, 7, -1, -1]);
        // out-of-range item slot is a no-op
        d.change_binding(50, &p1);
        assert_eq!(d.bindings, vec![-1, 7, -1, -1]);
        // circular never binds
        let mut c = SelectionRadial::new(SelectionMode::RadialCircular);
        c.change_binding(7, &p);
        assert_eq!(c.bindings, vec![-1; 10]);
    }

    #[test]
    fn draw_mode_is_two_for_the_selected_item_and_one_for_other_bound_slots() {
        let mut d = SelectionRadial::new(SelectionMode::Dpad4);
        d.bindings = vec![-1, 7, 9, -1];
        d.change_selection(1);
        assert_eq!(d.draw_mode(7), 2);
        assert_eq!(d.draw_mode(9), 1);
        assert_eq!(d.draw_mode(4), 0);
        d.change_selection(2);
        assert_eq!(d.draw_mode(7), 1);
        assert_eq!(d.draw_mode(9), 2);
    }

    #[test]
    fn copy_to_copies_selection_mode_count_and_bindings() {
        let mut a = SelectionRadial::new(SelectionMode::RadialCircular);
        a.bindings[3] = 21;
        a.change_selection(3);
        let mut b = SelectionRadial::new(SelectionMode::Dpad4);
        a.copy_to(&mut b);
        assert_eq!(b, a);
    }

    #[test]
    fn circular_up_selects_slot_0_and_down_selects_slot_5() {
        // right stick (0,-1): angle -72 deg after RotatedBy(-PI/2 + PI/10); ToRotation = -162 deg; +180 = 18 deg;
        // 18 / 36 = 0.5 -> 0. Down (0,1): 18 deg after rotation, ToRotation 18, +180 = 198, / 36 = 5.5 -> 5.
        let mut r = SelectionRadial::new(SelectionMode::RadialCircular);
        let mut p = pack();
        p.current.set_key_bool("RadialHotbar", true);
        r.update(&p, up());
        assert_eq!(r.selected_binding(), 0);
        assert_eq!(r.bindings, (0..10).collect::<Vec<i32>>());
        r.update(&p, down());
        assert_eq!(r.selected_binding(), 5);
    }

    #[test]
    fn circular_keeps_its_selection_on_release_and_below_the_0_3_threshold() {
        let mut r = SelectionRadial::new(SelectionMode::RadialCircular);
        let mut p = pack();
        p.current.set_key_bool("RadialHotbar", true);
        r.update(&p, up());
        assert_eq!(r.selected_binding(), 0);
        // a short stick (length 0.2 <= 0.3): num2 = -1 and the circular radial does not change
        r.update(&p, Thumbsticks { left: (0.0, 0.0), right: (0.0, -0.2) });
        assert_eq!(r.selected_binding(), 0);
        // released: no change either (clause 1 is false for the circular radial)
        r.update(&p, none());
        assert_eq!(r.selected_binding(), 0);
    }

    #[test]
    fn circular_left_stick_is_used_when_the_right_is_at_rest() {
        let mut r = SelectionRadial::new(SelectionMode::RadialCircular);
        let mut p = pack();
        p.current.set_key_bool("RadialHotbar", true);
        r.update(&p, Thumbsticks { left: (0.0, -1.0), right: (0.0, 0.0) });
        assert_eq!(r.selected_binding(), 0);
    }

    #[test]
    fn circular_does_not_move_without_its_trigger_but_rewrites_bindings() {
        let mut r = SelectionRadial::new(SelectionMode::RadialCircular);
        r.change_selection(3);
        r.bindings = vec![-1; 10];
        let p = pack();
        r.update(&p, up());
        assert_eq!(r.selected_binding(), 3);
        assert_eq!(r.bindings, (0..10).collect::<Vec<i32>>());
    }

    #[test]
    fn quicks_up_is_slot_0_down_is_slot_2_of_four() {
        // count 4: half a slot PI/4, rotation -45 deg. Up: ToRotation -135, +180 = 45, / 90 = 0.5 -> 0.
        // Down: rotation gives 45 deg; ToRotation 45, +180 = 225, / 90 = 2.5 -> 2.
        let mut q = SelectionRadial::new(SelectionMode::RadialQuicks);
        let mut p = pack();
        p.current.set_key_bool("RadialQuickbar", true);
        q.update(&p, up());
        assert_eq!(q.selected_binding(), 0);
        q.update(&p, down());
        assert_eq!(q.selected_binding(), 2);
    }

    #[test]
    fn quicks_deselects_on_release_but_not_on_a_short_stick() {
        let mut q = SelectionRadial::new(SelectionMode::RadialQuicks);
        let mut p = pack();
        p.current.set_key_bool("RadialQuickbar", true);
        q.update(&p, up());
        assert_eq!(q.selected_binding(), 0);
        // short stick: num2 = -1, the vector is not zero, so clause 3 is false: no change
        q.update(&p, Thumbsticks { left: (0.0, 0.0), right: (0.0, -0.2) });
        assert_eq!(q.selected_binding(), 0);
        // both sticks at rest: vector zero, num2 -1, not circular: ChangeSelection(-1)
        q.update(&p, none());
        assert_eq!(q.selected_binding(), -1);
    }

    #[test]
    fn quicks_without_its_trigger_only_rewrites_bindings() {
        let mut q = SelectionRadial::new(SelectionMode::RadialQuicks);
        q.change_selection(1);
        q.update(&pack(), up());
        assert_eq!(q.selected_binding(), 1);
        assert_eq!(q.bindings, vec![0, 1, 2, 3]);
    }

    #[test]
    fn radial_opacity_steps_by_0_25_up_and_0_15_down_clamped() {
        // ItemSlot.cs 3830 and 3867
        let mut o = 0.0_f32;
        let mut seen = Vec::new();
        for _ in 0..5 {
            o = radial_opacity_step(o, true);
            seen.push(o);
        }
        assert_eq!(seen, vec![0.25, 0.5, 0.75, 1.0, 1.0]);
        let o = radial_opacity_step(1.0, false);
        assert!((o - 0.85).abs() < 1e-6);
        let o = radial_opacity_step(o, false);
        assert!((o - 0.7).abs() < 1e-6);
        let o = radial_opacity_step(0.1, false);
        assert_eq!(o, 0.0);
    }

    #[test]
    fn layer_values_carry_the_triggers_and_the_radials() {
        let mut radials = PlayerRadials::new();
        radials.circular.change_selection(4);
        radials.quicks.bindings[2] = 30;
        let mut p = pack();
        p.current.set_key_bool("RadialQuickbar", true);
        let v = radial_layer_values(true, &p.current, &radials);
        assert!(v.using_gamepad);
        assert!(!v.radial_hotbar_trigger);
        assert!(v.radial_quickbar_trigger);
        assert_eq!(v.circular.selected_binding(), 4);
        assert_eq!(v.quicks.bindings[2], 30);
    }
}
