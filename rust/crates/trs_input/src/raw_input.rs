//! The raw device state that vanilla reads through XNA (plan 71, 9a4b): `Keyboard.GetState()`, `Mouse.GetState()` and
//! `GamePad.GetState()`, as one plain struct. The production caller (9b2) fills it from SDL through `trs_platform`; the
//! scripted replay (`replay::run_script`) fills it from a `input_script.tsv` row. Both feed the same
//! `InputState::run_input_tick`, so the two paths cannot diverge in the input rules.
//!
//! No SDL type is here. The gamepad part is kept as plain values; `GamePadInput` (plan 71, 9a5) is the only reader.

use crate::input_state::MouseState;
use crate::xna_gen::Keys;

/// `GamePadState` as the input layer reads it (plan 71, 9a5). `buttons` includes the stick and trigger bits the state
/// constructor sets (`gamepad::stick_and_trigger_bits`); the sticks and triggers are the processed values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GamepadState {
    /// `GamePadState.IsConnected`.
    pub connected: bool,
    /// The XNA `Buttons` flags that are down (`GamePadButtons`), as the bit values of `xna::button_from_name`.
    pub buttons: u32,
    /// `ThumbSticks.Left` (x, y), in -1..1.
    pub left_stick: (f32, f32),
    /// `ThumbSticks.Right` (x, y), in -1..1.
    pub right_stick: (f32, f32),
    /// `Triggers.Left` and `Triggers.Right`, in 0..1.
    pub triggers: (f32, f32),
}

/// `PlayerIndex` 0 to 3, as `GamePad.GetState(i)` for i in 0..4.
pub const PAD_COUNT: usize = 4;

/// The first connected pad of the four (PlayerInput.GamePadInput 982-991: the loop stops at the first `IsConnected`).
pub fn first_connected(pads: &[GamepadState; PAD_COUNT]) -> Option<&GamepadState> {
    pads.iter().find(|p| p.connected)
}

/// One tick of raw device state, as the three XNA reads return it.
///
/// `keys` is `Keyboard.GetState().GetPressedKeys()`. Vanilla reads it only while the window has focus
/// (`Main.DoUpdate_HandleInput`, Main.cs 18583-18584); the caller passes the device's keys anyway and
/// `InputState::run_input_tick` applies the focus rule. `mouse` is `Mouse.GetState()`, read every tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawInput {
    pub keys: Vec<Keys>,
    pub mouse: MouseState,
    /// `GamePad.GetState(0..4)`; `first_connected` picks the pad the input layer reads.
    pub gamepads: [GamepadState; PAD_COUNT],
}
