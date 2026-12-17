//! The gamepad glue (plan 71, sub-step 9b3): SDL3 gamepads to plain per-slot values in XNA's terms.
//!
//! What this module produces is a [`PlatformGamepad`] per player slot: the connected flag, the XNA `Buttons` bits
//! (`GamePadState.Buttons`, the stick and trigger bits included), the two sticks and the two triggers, with FNA's dead
//! zone shape already applied to the raw axes (FNA `GamePad.GetState`, `IndependentAxes`, read as reference only;
//! `trs_input/src/fna_facts.md`). The profile's own dead zones are applied later, by `trs_input`'s `GamePadInput`.
//!
//! Slots (FNA `SDL3_FNAPlatform`, `INTERNAL_AddInstance` / `INTERNAL_RemoveInstance`, read on 2026-12-17): a device
//! takes the first free of the four slots in connect order; removal frees its slot; a fifth device is ignored until a
//! slot is free. This is vanilla's "first connected of four" rule (`PlayerInput.GamePadInput`, PlayerInput.cs 976-991)
//! when the caller reads the first connected slot.
//!
//! `trs_platform` must not depend on `trs_input`, so the dead zone shapes, the stick and trigger bits and the button
//! translation are copied here with a comment at each constant. The tests pin the copies to the literal values that
//! `trs_input` uses (`trs_input::gamepad`, `trs_input::xna_gen`), so a change on either side fails a test.
//!
//! No SDL type leaves this module: [`GamepadSlots`] stays inside [`crate::Platform`] and the caller gets
//! [`PlatformGamepad`] values only. No rumble (vanilla has none).

use sdl3::gamepad::{Axis, Button, Gamepad};
use sdl3::GamepadSubsystem;
use sdl3::joystick::JoystickId;

/// The number of player slots (`GamePad.GAMEPAD_COUNT`, four).
pub const PAD_COUNT: usize = 4;

/// FNA's raw axis divisor for sticks and triggers (`GamePadThumbSticks` and `GamePadTriggers` inputs).
const AXIS_DIVISOR: f32 = 32767.0;

/// `GamePad.LeftDeadZone` (7849 / 32768). Copy of `trs_input::gamepad::LEFT_DEAD_ZONE`.
pub const LEFT_DEAD_ZONE: f32 = 7849.0 / 32768.0;
/// `GamePad.RightDeadZone` (8689 / 32768). Copy of `trs_input::gamepad::RIGHT_DEAD_ZONE`.
pub const RIGHT_DEAD_ZONE: f32 = 8689.0 / 32768.0;
/// `GamePad.TriggerThreshold` (30 / 255). Copy of `trs_input::gamepad::TRIGGER_THRESHOLD`.
pub const TRIGGER_THRESHOLD: f32 = 30.0 / 255.0;

/// The XNA vendor and product of the one pad that FNA marks as having a big button (`INTERNAL_AddInstance`).
const BIG_BUTTON_VENDOR: u16 = 0x045e;
const BIG_BUTTON_PRODUCT: u16 = 0x02a0;

/// The XNA `Buttons` bit values (`trs_input::xna::BUTTON_NAMES`, generated from FNA's `Buttons` enum). Copied here so
/// this crate needs no dependency on `trs_input`; the test `xna_bits_match_the_literal_table` pins them.
pub mod buttons {
    pub const DPAD_UP: u32 = 0x0000_0001;
    pub const DPAD_DOWN: u32 = 0x0000_0002;
    pub const DPAD_LEFT: u32 = 0x0000_0004;
    pub const DPAD_RIGHT: u32 = 0x0000_0008;
    pub const START: u32 = 0x0000_0010;
    pub const BACK: u32 = 0x0000_0020;
    pub const LEFT_STICK: u32 = 0x0000_0040;
    pub const RIGHT_STICK: u32 = 0x0000_0080;
    pub const LEFT_SHOULDER: u32 = 0x0000_0100;
    pub const RIGHT_SHOULDER: u32 = 0x0000_0200;
    pub const MISC1_EXT: u32 = 0x0000_0400;
    pub const BIG_BUTTON: u32 = 0x0000_0800;
    pub const A: u32 = 0x0000_1000;
    pub const B: u32 = 0x0000_2000;
    pub const X: u32 = 0x0000_4000;
    pub const Y: u32 = 0x0000_8000;
    pub const PADDLE1_EXT: u32 = 0x0001_0000;
    pub const PADDLE2_EXT: u32 = 0x0002_0000;
    pub const PADDLE3_EXT: u32 = 0x0004_0000;
    pub const PADDLE4_EXT: u32 = 0x0008_0000;
    pub const TOUCHPAD_EXT: u32 = 0x0010_0000;
    pub const LEFT_THUMBSTICK_LEFT: u32 = 0x0020_0000;
    pub const RIGHT_TRIGGER: u32 = 0x0040_0000;
    pub const LEFT_TRIGGER: u32 = 0x0080_0000;
    pub const RIGHT_THUMBSTICK_UP: u32 = 0x0100_0000;
    pub const RIGHT_THUMBSTICK_DOWN: u32 = 0x0200_0000;
    pub const RIGHT_THUMBSTICK_RIGHT: u32 = 0x0400_0000;
    pub const RIGHT_THUMBSTICK_LEFT: u32 = 0x0800_0000;
    pub const LEFT_THUMBSTICK_UP: u32 = 0x1000_0000;
    pub const LEFT_THUMBSTICK_DOWN: u32 = 0x2000_0000;
    pub const LEFT_THUMBSTICK_RIGHT: u32 = 0x4000_0000;
}

/// SDL3 gamepad button to XNA bits, as `trs_input::xna_gen::SDL_GAMEPAD_BUTTON_BITS` (generated from FNA's SDL3 map).
/// Each row: the `SDL_GamepadButton` value, the bit, and whether the bit needs the big-button capability. Guide and
/// Misc2 to Misc6 have no row, so they give no bit (FNA maps none of them). Misc1 has two rows: `Misc1EXT` always,
/// `BigButton` only with the capability.
const SDL_BUTTON_BITS: &[(u32, u32, bool)] = &[
    (0, buttons::A, false),
    (1, buttons::B, false),
    (2, buttons::X, false),
    (3, buttons::Y, false),
    (4, buttons::BACK, false),
    (15, buttons::BIG_BUTTON, true),
    (6, buttons::START, false),
    (7, buttons::LEFT_STICK, false),
    (8, buttons::RIGHT_STICK, false),
    (9, buttons::LEFT_SHOULDER, false),
    (10, buttons::RIGHT_SHOULDER, false),
    (11, buttons::DPAD_UP, false),
    (12, buttons::DPAD_DOWN, false),
    (13, buttons::DPAD_LEFT, false),
    (14, buttons::DPAD_RIGHT, false),
    (15, buttons::MISC1_EXT, false),
    (16, buttons::PADDLE1_EXT, false),
    (17, buttons::PADDLE2_EXT, false),
    (18, buttons::PADDLE3_EXT, false),
    (19, buttons::PADDLE4_EXT, false),
    (20, buttons::TOUCHPAD_EXT, false),
];

/// One player slot's gamepad state as plain values (the fields of XNA's `GamePadState`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlatformGamepad {
    /// `GamePadState.IsConnected`: a device is in this slot and the caller's focus rules let it be read.
    pub connected: bool,
    /// The XNA `Buttons` bits that are down: the buttons, then the stick and trigger bits from the processed values.
    pub buttons_mask: u32,
    /// `ThumbSticks.Left` (x, y), dead-zoned by FNA's independent-axes rule, Y up positive.
    pub left_stick: (f32, f32),
    /// `ThumbSticks.Right` (x, y), dead-zoned likewise.
    pub right_stick: (f32, f32),
    /// `Triggers.Left` and `Triggers.Right`, dead-zoned against `TRIGGER_THRESHOLD`, in 0..1.
    pub triggers: (f32, f32),
}

/// A raw stick axis as FNA reads it: the SDL value over 32767, with Y inverted (divided by -32767). No clamp (FNA does
/// not clamp here either; the value of -32768 is -1.0000305).
pub fn stick_axis_value(raw: i16, invert: bool) -> f32 {
    let v = raw as f32 / AXIS_DIVISOR;
    if invert {
        -v
    } else {
        v
    }
}

/// A raw trigger axis: the SDL value over 32767, 0 to 1 (no inversion).
pub fn trigger_axis_value(raw: i16) -> f32 {
    raw as f32 / AXIS_DIVISOR
}

/// One axis under FNA's independent-axes shape: `|v| <= dz` gives 0, otherwise `sign(v) * (|v| - dz) / (1 - dz)`.
/// Copy of `trs_input::gamepad::independent_axis`.
pub fn independent_axis(value: f32, dead_zone: f32) -> f32 {
    let magnitude = value.abs();
    if magnitude <= dead_zone {
        0.0
    } else {
        value.signum() * (magnitude - dead_zone) / (1.0 - dead_zone)
    }
}

/// A stick after the independent-axes shape (FNA's default `GamePad.GetState` mode).
pub fn process_stick(raw: (f32, f32), dead_zone: f32) -> (f32, f32) {
    (independent_axis(raw.0, dead_zone), independent_axis(raw.1, dead_zone))
}

/// A trigger after the shape: rescaled with `TRIGGER_THRESHOLD`, clamped to 0..1.
pub fn process_trigger(raw: f32) -> f32 {
    independent_axis(raw, TRIGGER_THRESHOLD).clamp(0.0, 1.0)
}

/// The stick direction bits and the trigger bits of FNA's `GamePadState` constructor, from the processed values. A
/// direction is set when its processed component is above the stick's dead zone (the second test, the "double dead
/// zone" quirk in `trs_input/src/fna_facts.md`); a trigger when its processed value is above `TRIGGER_THRESHOLD`.
/// Copy of `trs_input::gamepad::stick_and_trigger_bits`.
pub fn stick_and_trigger_bits(left: (f32, f32), right: (f32, f32), triggers: (f32, f32)) -> u32 {
    let mut bits = 0;
    if left.0 < -LEFT_DEAD_ZONE {
        bits |= buttons::LEFT_THUMBSTICK_LEFT;
    }
    if left.0 > LEFT_DEAD_ZONE {
        bits |= buttons::LEFT_THUMBSTICK_RIGHT;
    }
    if left.1 > LEFT_DEAD_ZONE {
        bits |= buttons::LEFT_THUMBSTICK_UP;
    }
    if left.1 < -LEFT_DEAD_ZONE {
        bits |= buttons::LEFT_THUMBSTICK_DOWN;
    }
    if right.0 < -RIGHT_DEAD_ZONE {
        bits |= buttons::RIGHT_THUMBSTICK_LEFT;
    }
    if right.0 > RIGHT_DEAD_ZONE {
        bits |= buttons::RIGHT_THUMBSTICK_RIGHT;
    }
    if right.1 > RIGHT_DEAD_ZONE {
        bits |= buttons::RIGHT_THUMBSTICK_UP;
    }
    if right.1 < -RIGHT_DEAD_ZONE {
        bits |= buttons::RIGHT_THUMBSTICK_DOWN;
    }
    if triggers.0 > TRIGGER_THRESHOLD {
        bits |= buttons::LEFT_TRIGGER;
    }
    if triggers.1 > TRIGGER_THRESHOLD {
        bits |= buttons::RIGHT_TRIGGER;
    }
    bits
}

/// The button bits for the pressed SDL buttons. `pressed` takes an `SDL_GamepadButton` value (0 to 20 are the ones
/// with a row; others are never asked for by [`read_pad`]). `big_button` is the controller's capability.
pub fn buttons_mask(pressed: impl Fn(u32) -> bool, big_button: bool) -> u32 {
    let mut mask = 0;
    for &(sdl_button, bit, needs_big_button) in SDL_BUTTON_BITS {
        if needs_big_button && !big_button {
            continue;
        }
        if pressed(sdl_button) {
            mask |= bit;
        }
    }
    mask
}

/// FNA's big-button capability: only the vendor and product pair it names (`INTERNAL_AddInstance`).
pub fn has_big_button(vendor: Option<u16>, product: Option<u16>) -> bool {
    vendor == Some(BIG_BUTTON_VENDOR) && product == Some(BIG_BUTTON_PRODUCT)
}

/// The processed state of one pad from its raw axes and its pressed buttons. This is the whole of the value
/// computation; [`GamepadSlots`] only reads the device into these inputs.
pub fn pad_state(
    connected: bool,
    raw_left: (i16, i16),
    raw_right: (i16, i16),
    raw_triggers: (i16, i16),
    pressed: impl Fn(u32) -> bool,
    big_button: bool,
) -> PlatformGamepad {
    if !connected {
        return PlatformGamepad::default();
    }
    let left = process_stick(
        (stick_axis_value(raw_left.0, false), stick_axis_value(raw_left.1, true)),
        LEFT_DEAD_ZONE,
    );
    let right = process_stick(
        (stick_axis_value(raw_right.0, false), stick_axis_value(raw_right.1, true)),
        RIGHT_DEAD_ZONE,
    );
    let triggers = (process_trigger(trigger_axis_value(raw_triggers.0)), process_trigger(trigger_axis_value(raw_triggers.1)));
    let mask = buttons_mask(pressed, big_button) | stick_and_trigger_bits(left, right, triggers);
    PlatformGamepad { connected: true, buttons_mask: mask, left_stick: left, right_stick: right, triggers }
}

/// The SDL `Button` for an `SDL_GamepadButton` value, for the values with a row in the table.
fn button_of(value: u32) -> Option<Button> {
    Some(match value {
        0 => Button::South,
        1 => Button::East,
        2 => Button::West,
        3 => Button::North,
        4 => Button::Back,
        6 => Button::Start,
        7 => Button::LeftStick,
        8 => Button::RightStick,
        9 => Button::LeftShoulder,
        10 => Button::RightShoulder,
        11 => Button::DPadUp,
        12 => Button::DPadDown,
        13 => Button::DPadLeft,
        14 => Button::DPadRight,
        15 => Button::Misc1,
        16 => Button::RightPaddle1,
        17 => Button::LeftPaddle1,
        18 => Button::RightPaddle2,
        19 => Button::LeftPaddle2,
        20 => Button::Touchpad,
        _ => return None,
    })
}

/// One occupied slot: the open device, its joystick instance id and its big-button capability.
struct Slot {
    instance: u32,
    pad: Gamepad,
    big_button: bool,
}

/// The four player slots of the open SDL gamepads. Lives inside [`crate::Platform`]; events come from its poll.
pub struct GamepadSlots {
    subsystem: GamepadSubsystem,
    slots: [Option<Slot>; PAD_COUNT],
}

impl GamepadSlots {
    /// Opens the gamepads already attached, in SDL's order (FNA's `ProgramInit` drains the same events).
    pub fn new(subsystem: GamepadSubsystem) -> Self {
        let mut s = Self { subsystem, slots: [None, None, None, None] };
        let attached = s.subsystem.gamepads().unwrap_or_default();
        for id in attached {
            s.add(id);
        }
        s
    }

    /// `GAMEPAD_ADDED` and `GAMEPAD_REMOVED`; every other event is ignored.
    pub fn on_event(&mut self, e: &sdl3::event::Event) {
        use sdl3::event::Event as E;
        match e {
            E::GamepadAdded { which, .. } => self.add(*which),
            E::GamepadRemoved { which, .. } => self.remove(*which),
            _ => {}
        }
    }

    /// The first free slot takes the device. A device already in a slot, or a fifth one, is not taken.
    fn add(&mut self, id: JoystickId) {
        let instance: u32 = id.into();
        if self.slots.iter().flatten().any(|s| s.instance == instance) {
            return;
        }
        let Some(free) = self.slots.iter().position(Option::is_none) else {
            return;
        };
        let Ok(pad) = self.subsystem.open(id) else {
            return;
        };
        let big_button = has_big_button(pad.vendor_id(), pad.product_id());
        self.slots[free] = Some(Slot { instance, pad, big_button });
    }

    /// Closes the device and frees its slot. An id with no slot is ignored (a fifth device, for example).
    fn remove(&mut self, id: JoystickId) {
        let instance: u32 = id.into();
        for slot in self.slots.iter_mut() {
            if slot.as_ref().is_some_and(|s| s.instance == instance) {
                *slot = None;
            }
        }
    }

    /// The four slots now. `block_entirely` is `Main.SettingBlockGamepadsEntirely`; `pads_usable` is
    /// `FocusHelper.AllowInputProcessingForGamepad` (focus or `AllowUnfocusedInputOnGamepad`). While either blocks, every
    /// slot reports disconnected, which is what vanilla's `GamePadInput` does after it reads the pads (PlayerInput.cs
    /// 992-998). The devices stay open: a focus change does not disconnect a pad (FNA does not either).
    pub fn snapshot(&self, block_entirely: bool, pads_usable: bool) -> [PlatformGamepad; PAD_COUNT] {
        let mut out = [PlatformGamepad::default(); PAD_COUNT];
        if block_entirely || !pads_usable {
            return out;
        }
        for (i, slot) in self.slots.iter().enumerate() {
            if let Some(s) = slot {
                out[i] = read_pad(s);
            }
        }
        out
    }
}

/// Reads one open device into the plain values.
fn read_pad(s: &Slot) -> PlatformGamepad {
    let pad = &s.pad;
    let connected = pad.connected();
    pad_state(
        connected,
        (pad.axis(Axis::LeftX), pad.axis(Axis::LeftY)),
        (pad.axis(Axis::RightX), pad.axis(Axis::RightY)),
        (pad.axis(Axis::TriggerLeft), pad.axis(Axis::TriggerRight)),
        |v| button_of(v).is_some_and(|b| pad.button(b)),
        s.big_button,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-6;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < EPS
    }

    /// The literal XNA values (`trs_input::xna::BUTTON_NAMES`, copied as text). A change in either crate fails here.
    #[test]
    fn xna_bits_match_the_literal_table() {
        let literal: &[(&str, u32)] = &[
            ("DPadUp", 0x1),
            ("DPadDown", 0x2),
            ("DPadLeft", 0x4),
            ("DPadRight", 0x8),
            ("Start", 0x10),
            ("Back", 0x20),
            ("LeftStick", 0x40),
            ("RightStick", 0x80),
            ("LeftShoulder", 0x100),
            ("RightShoulder", 0x200),
            ("Misc1EXT", 0x400),
            ("BigButton", 0x800),
            ("A", 0x1000),
            ("B", 0x2000),
            ("X", 0x4000),
            ("Y", 0x8000),
            ("Paddle1EXT", 0x10000),
            ("Paddle2EXT", 0x20000),
            ("Paddle3EXT", 0x40000),
            ("Paddle4EXT", 0x80000),
            ("TouchPadEXT", 0x100000),
            ("LeftThumbstickLeft", 0x200000),
            ("RightTrigger", 0x400000),
            ("LeftTrigger", 0x800000),
            ("RightThumbstickUp", 0x1000000),
            ("RightThumbstickDown", 0x2000000),
            ("RightThumbstickRight", 0x4000000),
            ("RightThumbstickLeft", 0x8000000),
            ("LeftThumbstickUp", 0x10000000),
            ("LeftThumbstickDown", 0x20000000),
            ("LeftThumbstickRight", 0x40000000),
        ];
        let ours = [
            buttons::DPAD_UP,
            buttons::DPAD_DOWN,
            buttons::DPAD_LEFT,
            buttons::DPAD_RIGHT,
            buttons::START,
            buttons::BACK,
            buttons::LEFT_STICK,
            buttons::RIGHT_STICK,
            buttons::LEFT_SHOULDER,
            buttons::RIGHT_SHOULDER,
            buttons::MISC1_EXT,
            buttons::BIG_BUTTON,
            buttons::A,
            buttons::B,
            buttons::X,
            buttons::Y,
            buttons::PADDLE1_EXT,
            buttons::PADDLE2_EXT,
            buttons::PADDLE3_EXT,
            buttons::PADDLE4_EXT,
            buttons::TOUCHPAD_EXT,
            buttons::LEFT_THUMBSTICK_LEFT,
            buttons::RIGHT_TRIGGER,
            buttons::LEFT_TRIGGER,
            buttons::RIGHT_THUMBSTICK_UP,
            buttons::RIGHT_THUMBSTICK_DOWN,
            buttons::RIGHT_THUMBSTICK_RIGHT,
            buttons::RIGHT_THUMBSTICK_LEFT,
            buttons::LEFT_THUMBSTICK_UP,
            buttons::LEFT_THUMBSTICK_DOWN,
            buttons::LEFT_THUMBSTICK_RIGHT,
        ];
        assert_eq!(literal.len(), ours.len());
        for ((name, value), ours) in literal.iter().zip(ours) {
            assert_eq!(*value, ours, "{name}");
            assert_eq!(value.count_ones(), 1, "{name} is one bit");
        }
        // The stick and trigger bits together are the mask trs_input skips in the button loop (2145386496).
        let sticks_and_triggers = buttons::LEFT_THUMBSTICK_LEFT
            | buttons::RIGHT_TRIGGER
            | buttons::LEFT_TRIGGER
            | buttons::RIGHT_THUMBSTICK_UP
            | buttons::RIGHT_THUMBSTICK_DOWN
            | buttons::RIGHT_THUMBSTICK_RIGHT
            | buttons::RIGHT_THUMBSTICK_LEFT
            | buttons::LEFT_THUMBSTICK_UP
            | buttons::LEFT_THUMBSTICK_DOWN
            | buttons::LEFT_THUMBSTICK_RIGHT;
        assert_eq!(sticks_and_triggers, 0x7FE0_0000);
        assert_eq!(sticks_and_triggers, 2_145_386_496);
    }

    /// The dead zone constants: literal copies of `trs_input::gamepad` (7849/32768, 8689/32768, 30/255).
    #[test]
    fn dead_zone_constants_match_fna() {
        assert!(close(LEFT_DEAD_ZONE, 0.239532));
        assert!(close(RIGHT_DEAD_ZONE, 0.265167));
        assert!(close(TRIGGER_THRESHOLD, 0.117647));
        assert_eq!(LEFT_DEAD_ZONE, 7849.0 / 32768.0);
        assert_eq!(RIGHT_DEAD_ZONE, 8689.0 / 32768.0);
        assert_eq!(TRIGGER_THRESHOLD, 30.0 / 255.0);
    }

    #[test]
    fn stick_axis_scales_by_32767_and_inverts_y() {
        assert_eq!(stick_axis_value(0, false), 0.0);
        assert_eq!(stick_axis_value(32767, false), 1.0);
        assert_eq!(stick_axis_value(-32767, false), -1.0);
        // -32768 is not clamped, as FNA does not clamp: -32768 / 32767.
        assert!(close(stick_axis_value(-32768, false), -32768.0 / 32767.0));
        // Y is inverted: up (a negative raw value) reads positive.
        assert_eq!(stick_axis_value(-32767, true), 1.0);
        assert_eq!(stick_axis_value(32767, true), -1.0);
        assert!(close(stick_axis_value(16384, true), -16384.0 / 32767.0));
    }

    #[test]
    fn trigger_axis_scales_0_to_1() {
        assert_eq!(trigger_axis_value(0), 0.0);
        assert_eq!(trigger_axis_value(32767), 1.0);
        assert!(close(trigger_axis_value(16384), 16384.0 / 32767.0));
    }

    #[test]
    fn independent_axis_is_zero_at_and_inside_the_dead_zone() {
        for dz in [LEFT_DEAD_ZONE, RIGHT_DEAD_ZONE, TRIGGER_THRESHOLD] {
            assert_eq!(independent_axis(0.0, dz), 0.0);
            assert_eq!(independent_axis(dz, dz), 0.0, "at the edge");
            assert_eq!(independent_axis(-dz, dz), 0.0, "at the negative edge");
            assert_eq!(independent_axis(dz * 0.5, dz), 0.0);
            assert_eq!(independent_axis(-dz * 0.99, dz), 0.0);
        }
    }

    #[test]
    fn independent_axis_rescales_just_outside_the_dead_zone() {
        // Just above the edge the output is a tiny positive; at 1 it is exactly 1; the sign is kept.
        let dz = LEFT_DEAD_ZONE;
        assert!(independent_axis(dz + 1e-4, dz) > 0.0);
        assert!(independent_axis(dz + 1e-4, dz) < 1e-3);
        assert!(independent_axis(-(dz + 1e-4), dz) < 0.0);
        assert!(close(independent_axis(1.0, dz), 1.0));
        assert!(close(independent_axis(-1.0, dz), -1.0));
        // Halfway between the edge and 1: half of the range.
        let mid = dz + (1.0 - dz) * 0.5;
        assert!(close(independent_axis(mid, dz), 0.5));
    }

    #[test]
    fn process_stick_applies_each_axis_on_its_own() {
        let (x, y) = process_stick((0.1, -1.0), LEFT_DEAD_ZONE);
        assert_eq!(x, 0.0, "x inside the zone");
        assert!(close(y, -1.0), "y at full deflection");
        // Independent axes, not circular: a diagonal inside both edges gives zero on both.
        let (x, y) = process_stick((0.2, 0.2), LEFT_DEAD_ZONE);
        assert_eq!((x, y), (0.0, 0.0));
    }

    #[test]
    fn trigger_is_zero_at_the_threshold_and_full_at_one() {
        assert_eq!(process_trigger(0.0), 0.0);
        assert_eq!(process_trigger(TRIGGER_THRESHOLD), 0.0);
        assert_eq!(process_trigger(TRIGGER_THRESHOLD * 0.99), 0.0);
        assert!(process_trigger(TRIGGER_THRESHOLD + 1e-4) > 0.0);
        assert!(close(process_trigger(1.0), 1.0));
    }

    /// The raw value of a trigger that gives a bit: just above the threshold; the processed value is tested again.
    #[test]
    fn trigger_bit_needs_the_processed_value_above_the_threshold() {
        // Raw 0.2 is above TRIGGER_THRESHOLD (0.1176) but its processed value (about 0.0956) is not above the
        // threshold, so the bit stays clear. A raw value of about 0.2215 is the first that sets it.
        let t = process_trigger(0.2);
        assert_eq!(stick_and_trigger_bits((0.0, 0.0), (0.0, 0.0), (t, 0.0)) & buttons::LEFT_TRIGGER, 0);
        let t_hi = process_trigger(0.25);
        assert_ne!(stick_and_trigger_bits((0.0, 0.0), (0.0, 0.0), (t_hi, 0.0)) & buttons::LEFT_TRIGGER, 0);
    }

    /// The double dead zone thresholds (plan 71, "Answers after the FNA read"): a processed value is tested against the
    /// dead zone a second time, so the raw edge where the bit sets is `2d - d*d`.
    #[test]
    fn stick_bits_use_the_processed_value_against_the_dead_zone_again() {
        let left_threshold = 2.0 * LEFT_DEAD_ZONE - LEFT_DEAD_ZONE * LEFT_DEAD_ZONE; // about 0.4217
        let right_threshold = 2.0 * RIGHT_DEAD_ZONE - RIGHT_DEAD_ZONE * RIGHT_DEAD_ZONE; // about 0.4600
        assert!((left_threshold - 0.4217).abs() < 1e-3);
        assert!((right_threshold - 0.4600).abs() < 1e-3);

        let just_below = process_stick((left_threshold - 0.005, 0.0), LEFT_DEAD_ZONE);
        assert_eq!(stick_and_trigger_bits(just_below, (0.0, 0.0), (0.0, 0.0)) & buttons::LEFT_THUMBSTICK_RIGHT, 0);
        let just_above = process_stick((left_threshold + 0.005, 0.0), LEFT_DEAD_ZONE);
        assert_ne!(stick_and_trigger_bits(just_above, (0.0, 0.0), (0.0, 0.0)) & buttons::LEFT_THUMBSTICK_RIGHT, 0);

        let r_below = process_stick((0.0, 0.0), RIGHT_DEAD_ZONE);
        assert_eq!(r_below, (0.0, 0.0));
        let r_just_below = process_stick((0.0, right_threshold - 0.005), RIGHT_DEAD_ZONE);
        assert_eq!(stick_and_trigger_bits((0.0, 0.0), r_just_below, (0.0, 0.0)) & buttons::RIGHT_THUMBSTICK_UP, 0);
        let r_just_above = process_stick((0.0, right_threshold + 0.005), RIGHT_DEAD_ZONE);
        assert_ne!(stick_and_trigger_bits((0.0, 0.0), r_just_above, (0.0, 0.0)) & buttons::RIGHT_THUMBSTICK_UP, 0);
    }

    #[test]
    fn stick_direction_bits_follow_the_sign() {
        let bits = stick_and_trigger_bits((-0.9, 0.9), (0.9, -0.9), (0.0, 0.0));
        assert_ne!(bits & buttons::LEFT_THUMBSTICK_LEFT, 0);
        assert_ne!(bits & buttons::LEFT_THUMBSTICK_UP, 0);
        assert_ne!(bits & buttons::RIGHT_THUMBSTICK_RIGHT, 0);
        assert_ne!(bits & buttons::RIGHT_THUMBSTICK_DOWN, 0);
        assert_eq!(bits & buttons::LEFT_THUMBSTICK_RIGHT, 0);
        assert_eq!(bits & buttons::LEFT_THUMBSTICK_DOWN, 0);
        assert_eq!(bits & buttons::RIGHT_THUMBSTICK_LEFT, 0);
        assert_eq!(bits & buttons::RIGHT_THUMBSTICK_UP, 0);
    }

    /// Each SDL button class maps to its XNA bit, and Guide and Misc2..Misc6 map to nothing.
    #[test]
    fn every_sdl_button_maps_to_its_xna_bit() {
        let expect: &[(u32, u32)] = &[
            (0, buttons::A),
            (1, buttons::B),
            (2, buttons::X),
            (3, buttons::Y),
            (4, buttons::BACK),
            (6, buttons::START),
            (7, buttons::LEFT_STICK),
            (8, buttons::RIGHT_STICK),
            (9, buttons::LEFT_SHOULDER),
            (10, buttons::RIGHT_SHOULDER),
            (11, buttons::DPAD_UP),
            (12, buttons::DPAD_DOWN),
            (13, buttons::DPAD_LEFT),
            (14, buttons::DPAD_RIGHT),
            (16, buttons::PADDLE1_EXT),
            (17, buttons::PADDLE2_EXT),
            (18, buttons::PADDLE3_EXT),
            (19, buttons::PADDLE4_EXT),
            (20, buttons::TOUCHPAD_EXT),
        ];
        for &(sdl, bit) in expect {
            assert_eq!(buttons_mask(|v| v == sdl, false), bit, "sdl {sdl}");
        }
        // Guide (5) and Misc2..Misc6 (21..25) give nothing, big button or not.
        for sdl in [5u32, 21, 22, 23, 24, 25] {
            assert_eq!(buttons_mask(|v| v == sdl, true), 0, "sdl {sdl}");
        }
    }

    /// Misc1 is `Misc1EXT` always and `BigButton` only with the capability.
    #[test]
    fn misc1_is_the_big_button_only_with_the_capability() {
        assert_eq!(buttons_mask(|v| v == 15, false), buttons::MISC1_EXT);
        assert_eq!(buttons_mask(|v| v == 15, true), buttons::MISC1_EXT | buttons::BIG_BUTTON);
    }

    #[test]
    fn big_button_capability_is_the_one_vendor_and_product_pair() {
        assert!(has_big_button(Some(0x045e), Some(0x02a0)));
        assert!(!has_big_button(Some(0x045e), Some(0x02ff)));
        assert!(!has_big_button(Some(0x054c), Some(0x02a0)));
        assert!(!has_big_button(None, None));
    }

    #[test]
    fn several_buttons_at_once_are_all_set() {
        let pressed = |v: u32| v == 0 || v == 11 || v == 20;
        assert_eq!(buttons_mask(pressed, false), buttons::A | buttons::DPAD_UP | buttons::TOUCHPAD_EXT);
    }

    #[test]
    fn disconnected_pad_is_all_zero() {
        let s = pad_state(false, (32767, 32767), (0, 0), (32767, 32767), |_| true, true);
        assert_eq!(s, PlatformGamepad::default());
        assert!(!s.connected);
    }

    /// A connected pad: the raw axes go through the shapes, the buttons and the derived bits are combined.
    #[test]
    fn connected_pad_combines_axes_buttons_and_derived_bits() {
        let s = pad_state(true, (32767, 0), (0, -32767), (32767, 0), |v| v == 0, false);
        assert!(s.connected);
        assert!(close(s.left_stick.0, 1.0));
        assert_eq!(s.left_stick.1, 0.0);
        assert_eq!(s.right_stick.0, 0.0);
        assert!(close(s.right_stick.1, 1.0), "right Y inverted: raw -32767 is up");
        assert!(close(s.triggers.0, 1.0));
        assert_eq!(s.triggers.1, 0.0);
        assert_ne!(s.buttons_mask & buttons::A, 0);
        assert_ne!(s.buttons_mask & buttons::LEFT_THUMBSTICK_RIGHT, 0);
        assert_ne!(s.buttons_mask & buttons::RIGHT_THUMBSTICK_UP, 0);
        assert_ne!(s.buttons_mask & buttons::LEFT_TRIGGER, 0);
        assert_eq!(s.buttons_mask & buttons::RIGHT_TRIGGER, 0);
    }

    /// The stick edges in raw counts: 7849 is the left dead zone edge (0.2395 over 32767 is just above it, 7800 is
    /// well inside), so the output goes from 0 to a tiny positive between them.
    #[test]
    fn left_stick_raw_edge_counts() {
        let inside = pad_state(true, (7800, 0), (0, 0), (0, 0), |_| false, false);
        assert_eq!(inside.left_stick.0, 0.0);
        let at_edge = pad_state(true, (7849, 0), (0, 0), (0, 0), |_| false, false);
        assert!(at_edge.left_stick.0 >= 0.0 && at_edge.left_stick.0 < 1e-4);
        let past = pad_state(true, (7900, 0), (0, 0), (0, 0), |_| false, false);
        assert!(past.left_stick.0 > at_edge.left_stick.0);
    }

    /// The trigger threshold in raw counts: 30/255 of 32767 is about 3855.
    #[test]
    fn trigger_raw_edge_counts() {
        let inside = pad_state(true, (0, 0), (0, 0), (3800, 0), |_| false, false);
        assert_eq!(inside.triggers.0, 0.0);
        assert_eq!(inside.buttons_mask & buttons::LEFT_TRIGGER, 0);
        let past = pad_state(true, (0, 0), (0, 0), (5000, 0), |_| false, false);
        assert!(past.triggers.0 > 0.0);
    }

    // The SDL tests. Each one skips with a message when SDL3 cannot start or cannot attach virtual joysticks; they
    // open no window and no audio device. One process-wide lock: SDL's joystick state is shared.
    static SDL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn virtual_pad_description() -> sdl3::joystick::VirtualJoystickDescription {
        use sdl3::gamepad::{Axis as A, Button as B};
        use sdl3::joystick::{JoystickType, VirtualJoystickDescription};
        let mut d = VirtualJoystickDescription::new().name("trs_platform test pad").joystick_type(JoystickType::Gamepad);
        for a in [A::LeftX, A::LeftY, A::RightX, A::RightY, A::TriggerLeft, A::TriggerRight] {
            d = d.with_axis(a);
        }
        for b in [
            B::South,
            B::East,
            B::West,
            B::North,
            B::Back,
            B::Guide,
            B::Start,
            B::LeftStick,
            B::RightStick,
            B::LeftShoulder,
            B::RightShoulder,
            B::DPadUp,
            B::DPadDown,
            B::DPadLeft,
            B::DPadRight,
            B::Misc1,
            B::RightPaddle1,
            B::LeftPaddle1,
            B::RightPaddle2,
            B::LeftPaddle2,
            B::Touchpad,
        ] {
            d = d.with_button(b);
        }
        d
    }

    /// Drives virtual pads through the real SDL event path: attach, axes and buttons, hot-plug order over four slots.
    #[test]
    fn virtual_gamepads_through_sdl() {
        let _guard = SDL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sdl = match sdl3::init() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("skipped: SDL3 init failed: {e}");
                return;
            }
        };
        let (gp, joy) = match (sdl.gamepad(), sdl.joystick()) {
            (Ok(g), Ok(j)) => (g, j),
            (Err(e), _) | (_, Err(e)) => {
                eprintln!("skipped: SDL3 gamepad or joystick subsystem: {e}");
                return;
            }
        };
        let mut pump = sdl.event_pump().expect("event pump");
        let mut slots = GamepadSlots::new(gp.clone());

        // Attach one virtual pad; if SDL cannot make one, skip.
        let first = match joy.attach_virtual_joystick(virtual_pad_description()) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("skipped: SDL3 virtual joysticks not available: {e}");
                return;
            }
        };
        let id_of = |c: &sdl3::joystick::VirtualJoystickConnection| -> u32 { c.id().into() };
        let mut pads: Vec<Option<sdl3::joystick::VirtualJoystickConnection>> = vec![Some(first)];
        let pump_once = |pump: &mut sdl3::EventPump, slots: &mut GamepadSlots| {
            pump.pump_events();
            for e in pump.poll_iter() {
                slots.on_event(&e);
            }
        };
        pump_once(&mut pump, &mut slots);
        let v = slots.snapshot(false, true);
        if !v[0].connected {
            eprintln!("skipped: the virtual pad did not show up as a gamepad (mapping)");
            return;
        }

        // Script of axes and buttons on pad 0, through the device. Expected values come from the pure functions, and
        // the raw counts are read back from SDL so the test does not assume how SDL scales a trigger.
        let dev = joy.open(pads[0].as_ref().unwrap().id()).expect("open virtual device");
        // A gamepad handle of the test's own, for the read-back of the raw counts.
        let handle = gp.open(pads[0].as_ref().unwrap().id()).expect("open gamepad handle");
        let script: &[(i16, i16, i16, i16, i16, i16, &[u32])] = &[
            (0, 0, 0, 0, 0, 0, &[]),
            (7849, 0, 0, 0, 0, 0, &[]),
            (-7849, 0, 0, 0, 0, 0, &[]),
            (0, 16000, 0, 0, 0, 0, &[]),
            (0, 0, 16000, -16000, 0, 0, &[]),
            (0, 0, 0, 0, 20000, 0, &[]),
            (0, 0, 0, 0, 0, 0, &[0, 11]),
            (0, 0, 0, 0, 0, 0, &[15]),
            (0, 0, 0, 0, 0, 0, &[]),
        ];
        for (step, &(lx, ly, rx, ry, lt, rt, pressed)) in script.iter().enumerate() {
            let axes = [(0u32, lx), (1, ly), (2, rx), (3, ry), (4, lt), (5, rt)];
            for (a, v) in axes {
                dev.set_virtual_axis(a, v).expect("set axis");
            }
            for b in 0..21u32 {
                dev.set_virtual_button(b, pressed.contains(&b)).expect("set button");
            }
            pump_once(&mut pump, &mut slots);
            let got = slots.snapshot(false, true)[0];
            let raw = |a: Axis| -> i16 { handle.axis(a) };
            let read = (
                (raw(Axis::LeftX), raw(Axis::LeftY)),
                (raw(Axis::RightX), raw(Axis::RightY)),
                (raw(Axis::TriggerLeft), raw(Axis::TriggerRight)),
            );
            let want = pad_state(true, read.0, read.1, read.2, |v| pressed.contains(&v), false);
            // The big button is not in the expectation: the virtual device is not FNA's one vendor and product.
            assert!(got.connected, "step {step}");
            assert_eq!(got.left_stick, want.left_stick, "step {step} left stick");
            assert_eq!(got.right_stick, want.right_stick, "step {step} right stick");
            assert_eq!(got.triggers, want.triggers, "step {step} triggers");
            assert_eq!(got.buttons_mask, want.buttons_mask, "step {step} buttons");
        }
        drop(dev);

        // Hot-plug order over four slots: fill, a fifth is ignored, unplug slot 1, the next takes slot 1.
        for _ in 0..3 {
            let c = joy.attach_virtual_joystick(virtual_pad_description()).expect("attach");
            pads.push(Some(c));
        }
        pump_once(&mut pump, &mut slots);
        let fifth = joy.attach_virtual_joystick(virtual_pad_description()).expect("attach fifth");
        pump_once(&mut pump, &mut slots);
        let full = slots.snapshot(false, true);
        assert!(full.iter().all(|p| p.connected), "four slots full: {full:?}");
        let fifth_id = id_of(&fifth);
        // Unplug the second pad (slot 1): its slot clears, the others stay put.
        let slot1_id = id_of(pads[1].as_ref().unwrap());
        pads[1] = None;
        pump_once(&mut pump, &mut slots);
        pump_once(&mut pump, &mut slots);
        let after = slots.snapshot(false, true);
        assert!(!after[1].connected, "slot 1 cleared");
        assert!(after[0].connected && after[2].connected && after[3].connected);
        let _ = (slot1_id, fifth_id);
        // A new device takes the lowest free slot: slot 1.
        let refill = joy.attach_virtual_joystick(virtual_pad_description()).expect("attach refill");
        pump_once(&mut pump, &mut slots);
        pump_once(&mut pump, &mut slots);
        let again = slots.snapshot(false, true);
        assert!(again.iter().all(|p| p.connected), "refill took slot 1: {again:?}");
        drop(refill);
        drop(fifth);
        drop(pads);
        pump_once(&mut pump, &mut slots);
        pump_once(&mut pump, &mut slots);
        let none = slots.snapshot(false, true);
        assert!(none.iter().all(|p| !p.connected), "all unplugged: {none:?}");

        // The focus and block rules: every slot reads disconnected while either blocks; devices stay open.
        let c = joy.attach_virtual_joystick(virtual_pad_description()).expect("attach focus pad");
        pump_once(&mut pump, &mut slots);
        pump_once(&mut pump, &mut slots);
        assert!(slots.snapshot(false, true)[0].connected);
        assert!(slots.snapshot(true, true).iter().all(|p| !p.connected), "blocked entirely");
        assert!(slots.snapshot(false, false).iter().all(|p| !p.connected), "not usable unfocused");
        assert!(slots.snapshot(false, true)[0].connected, "open devices stay connected");
        drop(c);
    }
}
