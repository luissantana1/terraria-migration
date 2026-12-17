//! The XNA gamepad values as FNA gives them (plan 71, 9a5; the rules are FNA's, read as reference only, see
//! `fna_facts.md`): the dead zone shapes of `GamePad.GetState` and the button bits that `GamePadState`'s constructor sets
//! from the processed values.
//!
//! The double dead zone quirk (plan 71 "Answers after the FNA read"): the constructor tests the already-processed stick
//! and trigger values against the same dead zone again. So a raw left stick must exceed about 0.4217 before its direction
//! bit is set (`2d - d*d` for `d = 7849 / 32768`), a raw right stick about 0.4600, and a raw trigger about 0.2215
//! (`2t - t*t` for `t = 30 / 255`). The bits are kept as vanilla has them. PlayerInput's direction tests read the
//! processed values against the profile's dead zones and never read these bits (the loop skips bits 21-30,
//! `GAMEPAD_LOOP_SKIP_MASK`), so the bits only reach the state that the replay and the SDL glue (9b3) build.
//!
//! Sticks and triggers are plain floats here: the raw device axis is already divided by 32767 (32767 for the sticks,
//! 255 for the trigger scale in FNA's constants), as FNA does before the shape is applied.

use crate::raw_input::GamepadState;

/// `GamePad.LeftDeadZone` (7849 / 32768).
pub const LEFT_DEAD_ZONE: f32 = 7849.0 / 32768.0;
/// `GamePad.RightDeadZone` (8689 / 32768).
pub const RIGHT_DEAD_ZONE: f32 = 8689.0 / 32768.0;
/// `GamePad.TriggerThreshold` (30 / 255).
pub const TRIGGER_THRESHOLD: f32 = 30.0 / 255.0;

/// `Buttons` bits the state constructor sets from the sticks and triggers (XNA values, `BUTTON_NAMES`).
pub const RIGHT_TRIGGER: u32 = 0x0040_0000;
pub const LEFT_TRIGGER: u32 = 0x0080_0000;
pub const RIGHT_THUMBSTICK_UP: u32 = 0x0100_0000;
pub const RIGHT_THUMBSTICK_DOWN: u32 = 0x0200_0000;
pub const RIGHT_THUMBSTICK_RIGHT: u32 = 0x0400_0000;
pub const RIGHT_THUMBSTICK_LEFT: u32 = 0x0800_0000;
pub const LEFT_THUMBSTICK_UP: u32 = 0x1000_0000;
pub const LEFT_THUMBSTICK_DOWN: u32 = 0x2000_0000;
pub const LEFT_THUMBSTICK_RIGHT: u32 = 0x4000_0000;
pub const LEFT_THUMBSTICK_LEFT: u32 = 0x0020_0000;

/// The dead zone shape `GamePad.GetState` applies (FNA's `GamePadDeadZone`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadZoneMode {
    /// No dead zone on the sticks; triggers are only clamped to 0..1.
    None,
    /// Per axis: `|v| <= dz` gives 0, otherwise `sign(v) * (|v| - dz) / (1 - dz)`.
    IndependentAxes,
    /// On the vector: a length at or below `dz` gives (0, 0); otherwise the vector is rescaled to `(L - dz) / (1 - dz)`
    /// and normalised when its squared length is above 1.
    Circular,
}

/// One axis under the independent-axes shape (FNA `GamePadThumbSticks` / `GamePadTriggers`).
pub fn independent_axis(value: f32, dead_zone: f32) -> f32 {
    let magnitude = value.abs();
    if magnitude <= dead_zone {
        0.0
    } else {
        value.signum() * (magnitude - dead_zone) / (1.0 - dead_zone)
    }
}

/// A stick after the dead zone shape. `raw` is the device value in -1..1 (Y is up positive, as XNA reports it).
pub fn process_stick(raw: (f32, f32), dead_zone: f32, mode: DeadZoneMode) -> (f32, f32) {
    match mode {
        DeadZoneMode::None => raw,
        DeadZoneMode::IndependentAxes => (independent_axis(raw.0, dead_zone), independent_axis(raw.1, dead_zone)),
        DeadZoneMode::Circular => {
            let length = (raw.0 * raw.0 + raw.1 * raw.1).sqrt();
            if length <= dead_zone {
                return (0.0, 0.0);
            }
            let scale = ((length - dead_zone) / (1.0 - dead_zone)) / length;
            let (mut x, mut y) = (raw.0 * scale, raw.1 * scale);
            let squared = x * x + y * y;
            if squared > 1.0 {
                let inverse = 1.0 / squared.sqrt();
                x *= inverse;
                y *= inverse;
            }
            (x, y)
        }
    }
}

/// A trigger after the dead zone shape: clamped to 0..1, and rescaled with `TRIGGER_THRESHOLD` in the two dead-zone modes.
pub fn process_trigger(raw: f32, mode: DeadZoneMode) -> f32 {
    match mode {
        DeadZoneMode::None => raw.clamp(0.0, 1.0),
        _ => independent_axis(raw, TRIGGER_THRESHOLD).clamp(0.0, 1.0),
    }
}

/// The stick direction bits and the trigger bits of `GamePadState`'s constructor, from the processed values (the double
/// dead zone test, see the module comment). A stick direction is set when its processed component is above its dead
/// zone in that direction; a trigger when its processed value is above `TRIGGER_THRESHOLD`.
pub fn stick_and_trigger_bits(left: (f32, f32), right: (f32, f32), triggers: (f32, f32)) -> u32 {
    let mut bits = 0;
    if left.0 < -LEFT_DEAD_ZONE {
        bits |= LEFT_THUMBSTICK_LEFT;
    }
    if left.0 > LEFT_DEAD_ZONE {
        bits |= LEFT_THUMBSTICK_RIGHT;
    }
    if left.1 > LEFT_DEAD_ZONE {
        bits |= LEFT_THUMBSTICK_UP;
    }
    if left.1 < -LEFT_DEAD_ZONE {
        bits |= LEFT_THUMBSTICK_DOWN;
    }
    if right.0 < -RIGHT_DEAD_ZONE {
        bits |= RIGHT_THUMBSTICK_LEFT;
    }
    if right.0 > RIGHT_DEAD_ZONE {
        bits |= RIGHT_THUMBSTICK_RIGHT;
    }
    if right.1 > RIGHT_DEAD_ZONE {
        bits |= RIGHT_THUMBSTICK_UP;
    }
    if right.1 < -RIGHT_DEAD_ZONE {
        bits |= RIGHT_THUMBSTICK_DOWN;
    }
    if triggers.0 > TRIGGER_THRESHOLD {
        bits |= LEFT_TRIGGER;
    }
    if triggers.1 > TRIGGER_THRESHOLD {
        bits |= RIGHT_TRIGGER;
    }
    bits
}

/// A connected pad's state as the constructor makes it: the given button bits, plus the bits derived from the processed
/// sticks and triggers. `connected` is `IsConnected`.
pub fn gamepad_state(connected: bool, buttons: u32, left: (f32, f32), right: (f32, f32), triggers: (f32, f32)) -> GamepadState {
    GamepadState {
        connected,
        buttons: buttons | stick_and_trigger_bits(left, right, triggers),
        left_stick: left,
        right_stick: right,
        triggers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xna::button_from_name;

    const EPS: f32 = 1e-6;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < EPS
    }

    #[test]
    fn constants_match_fna_and_the_xna_bit_names() {
        assert!(close(LEFT_DEAD_ZONE, 0.239_532_5));
        assert!(close(RIGHT_DEAD_ZONE, 0.265_167_5));
        assert!(close(TRIGGER_THRESHOLD, 0.117_647_06));
        assert_eq!(button_from_name("LeftThumbstickLeft"), Some(LEFT_THUMBSTICK_LEFT));
        assert_eq!(button_from_name("RightTrigger"), Some(RIGHT_TRIGGER));
        assert_eq!(button_from_name("LeftTrigger"), Some(LEFT_TRIGGER));
        assert_eq!(button_from_name("RightThumbstickRight"), Some(RIGHT_THUMBSTICK_RIGHT));
        assert_eq!(button_from_name("LeftThumbstickUp"), Some(LEFT_THUMBSTICK_UP));
        assert_eq!(button_from_name("LeftThumbstickDown"), Some(LEFT_THUMBSTICK_DOWN));
        assert_eq!(button_from_name("LeftThumbstickRight"), Some(LEFT_THUMBSTICK_RIGHT));
        assert_eq!(button_from_name("RightThumbstickUp"), Some(RIGHT_THUMBSTICK_UP));
        assert_eq!(button_from_name("RightThumbstickDown"), Some(RIGHT_THUMBSTICK_DOWN));
        assert_eq!(button_from_name("RightThumbstickLeft"), Some(RIGHT_THUMBSTICK_LEFT));
    }

    #[test]
    fn independent_axis_is_zero_at_and_below_the_edge() {
        let dz = 0.25;
        assert_eq!(independent_axis(0.25, dz), 0.0, "at the edge gives zero");
        assert_eq!(independent_axis(-0.25, dz), 0.0, "at the negative edge gives zero");
        assert_eq!(independent_axis(0.2499, dz), 0.0, "just below gives zero");
        assert_eq!(independent_axis(-0.2499, dz), 0.0);
    }

    #[test]
    fn independent_axis_rescales_just_above_the_edge_and_reaches_one() {
        let dz = 0.25;
        assert!(close(independent_axis(0.2501, dz), 0.0001 / 0.75));
        assert!(close(independent_axis(-0.2501, dz), -0.0001 / 0.75));
        assert!(close(independent_axis(0.625, dz), 0.5), "(0.625 - 0.25) / 0.75");
        assert!(close(independent_axis(1.0, dz), 1.0));
        assert!(close(independent_axis(-1.0, dz), -1.0));
    }

    #[test]
    fn stick_shapes_none_and_independent_axes() {
        assert_eq!(process_stick((0.1, -0.9), 0.3, DeadZoneMode::None), (0.1, -0.9));
        let (x, y) = process_stick((0.5, -0.3), 0.4, DeadZoneMode::IndependentAxes);
        assert!(close(x, 0.1 / 0.6));
        assert_eq!(y, 0.0, "-0.3 is inside the Y dead zone 0.4");
    }

    #[test]
    fn stick_shape_circular_zeroes_inside_and_normalises_outside() {
        assert_eq!(process_stick((0.1, 0.2), 0.25, DeadZoneMode::Circular), (0.0, 0.0), "length 0.2236 is inside");
        // Length exactly at the edge: 0.25 along x gives (0, 0), not a tiny vector.
        assert_eq!(process_stick((0.25, 0.0), 0.25, DeadZoneMode::Circular), (0.0, 0.0));
        let (x, y) = process_stick((0.5, 0.0), 0.25, DeadZoneMode::Circular);
        assert!(close(x, 0.25 / 0.75));
        assert_eq!(y, 0.0);
        // Length above 1 after the shape is normalised (1.2 along x and 1.2 along y, dead zone 0).
        let (x, y) = process_stick((1.2, 1.2), 0.0, DeadZoneMode::Circular);
        assert!(close((x * x + y * y).sqrt(), 1.0));
    }

    #[test]
    fn trigger_shapes_clamp_or_rescale_with_the_threshold() {
        assert_eq!(process_trigger(1.5, DeadZoneMode::None), 1.0);
        assert_eq!(process_trigger(0.1, DeadZoneMode::None), 0.1, "no dead zone in None mode");
        assert_eq!(process_trigger(TRIGGER_THRESHOLD, DeadZoneMode::IndependentAxes), 0.0);
        assert!(close(process_trigger(1.0, DeadZoneMode::IndependentAxes), 1.0));
        assert!(close(process_trigger(1.0, DeadZoneMode::Circular), 1.0));
    }

    #[test]
    fn left_stick_direction_bit_at_just_below_and_just_above_the_double_edge() {
        // The processed value for raw 0.4215 is about 0.23926 (not above LEFT_DEAD_ZONE): no bit.
        let below = process_stick((-0.4215, 0.0), LEFT_DEAD_ZONE, DeadZoneMode::IndependentAxes);
        assert_eq!(stick_and_trigger_bits((below.0, 0.0), (0.0, 0.0), (0.0, 0.0)) & LEFT_THUMBSTICK_LEFT, 0);
        // Raw 0.4219 is about 0.23985 (above): the bit sets.
        let above = process_stick((-0.4219, 0.0), LEFT_DEAD_ZONE, DeadZoneMode::IndependentAxes);
        assert_ne!(stick_and_trigger_bits((above.0, 0.0), (0.0, 0.0), (0.0, 0.0)) & LEFT_THUMBSTICK_LEFT, 0);
        // The processed value is non-zero from the first edge (0.2395), so the processed value is not a zero test.
        assert!(process_stick((-0.25, 0.0), LEFT_DEAD_ZONE, DeadZoneMode::IndependentAxes).0 < 0.0);
    }

    #[test]
    fn right_and_trigger_double_edges() {
        // Right stick: 2d - d*d with d = 8689 / 32768 is about 0.4600.
        let below = process_stick((0.4595, 0.0), RIGHT_DEAD_ZONE, DeadZoneMode::IndependentAxes);
        assert_eq!(stick_and_trigger_bits((0.0, 0.0), below, (0.0, 0.0)) & RIGHT_THUMBSTICK_RIGHT, 0);
        let above = process_stick((0.4605, 0.0), RIGHT_DEAD_ZONE, DeadZoneMode::IndependentAxes);
        assert_ne!(stick_and_trigger_bits((0.0, 0.0), above, (0.0, 0.0)) & RIGHT_THUMBSTICK_RIGHT, 0);
        // Trigger: 2t - t*t with t = 30 / 255 is about 0.2215.
        let t_below = process_trigger(0.2210, DeadZoneMode::IndependentAxes);
        assert_eq!(stick_and_trigger_bits((0.0, 0.0), (0.0, 0.0), (t_below, 0.0)) & LEFT_TRIGGER, 0);
        let t_above = process_trigger(0.2220, DeadZoneMode::IndependentAxes);
        assert_ne!(stick_and_trigger_bits((0.0, 0.0), (0.0, 0.0), (t_above, 0.0)) & LEFT_TRIGGER, 0);
    }

    #[test]
    fn stick_bits_follow_the_sign_of_each_direction() {
        let bits = stick_and_trigger_bits((0.9, -0.9), (-0.9, 0.9), (0.9, 0.9));
        assert_ne!(bits & LEFT_THUMBSTICK_RIGHT, 0);
        assert_ne!(bits & LEFT_THUMBSTICK_DOWN, 0);
        assert_ne!(bits & RIGHT_THUMBSTICK_LEFT, 0);
        assert_ne!(bits & RIGHT_THUMBSTICK_UP, 0);
        assert_ne!(bits & LEFT_TRIGGER, 0);
        assert_ne!(bits & RIGHT_TRIGGER, 0);
        assert_eq!(bits & (LEFT_THUMBSTICK_LEFT | LEFT_THUMBSTICK_UP | RIGHT_THUMBSTICK_RIGHT | RIGHT_THUMBSTICK_DOWN), 0);
    }

    #[test]
    fn gamepad_state_ors_the_given_buttons_with_the_derived_bits() {
        let state = gamepad_state(true, 0x1000, (-0.9, 0.0), (0.0, 0.0), (0.0, 0.0));
        assert!(state.connected);
        assert_eq!(state.buttons, 0x1000 | LEFT_THUMBSTICK_LEFT);
        assert_eq!(state.left_stick, (-0.9, 0.0));
    }
}
