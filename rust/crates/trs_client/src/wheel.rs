//! The mouse wheel of the frame for the pages (`PlayerInput.ScrollWheelDeltaForUI`): 120 a notch, up is positive. The main loop sets it once a
//! frame, before any page's update; the pages' `FrameInput` reads it.

use std::cell::Cell;

thread_local! {
    static DELTA: Cell<i32> = const { Cell::new(0) };
}

/// The wheel of this frame.
pub fn set(delta: i32) {
    DELTA.with(|d| d.set(delta));
}

/// The wheel for a page's `FrameInput::scroll`.
pub fn delta() -> i32 {
    DELTA.with(|d| d.get())
}

/// Whole notches (`ScrollWheelDelta / 120`).
pub fn notches() -> i32 {
    delta() / 120
}
