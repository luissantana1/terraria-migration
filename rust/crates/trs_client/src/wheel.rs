//! The mouse wheel of the frame for the pages (`PlayerInput.ScrollWheelDeltaForUI`): 120 a notch, up is positive. The main loop sets it once a
//! frame, before any page's update; the pages' `FrameInput` reads it.

use std::cell::Cell;

thread_local! {
    static DELTA: Cell<i32> = const { Cell::new(0) };
    static FINE: Cell<f32> = const { Cell::new(0.0) };
}

/// The wheel of this frame.
pub fn set(delta: i32) {
    DELTA.with(|d| d.set(delta));
}

/// The wheel for a page's `FrameInput::scroll`.
pub fn delta() -> i32 {
    DELTA.with(|d| d.get())
}

/// The frame's wheel with its parts of a notch, which vanilla drops (a touchpad, a wheel with a fine step). For `for_pages`.
pub fn set_fine(delta: f32) {
    FINE.with(|d| d.set(delta));
}

pub fn fine() -> f32 {
    FINE.with(|d| d.get())
}

/// For the pages with long lists: a notch takes them a good part of their height, and a part of one moves them too.
pub fn for_pages() -> i32 {
    (fine() * 2.5).round() as i32
}

/// Whole notches (`ScrollWheelDelta / 120`).
pub fn notches() -> i32 {
    delta() / 120
}
