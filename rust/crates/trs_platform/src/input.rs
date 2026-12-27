//! The raw device state of one tick, collected from the window's events (plan 71, 9b1).
//!
//! [`RawInputCollector`] consumes [`Event`]s and [`snapshot`](RawInputCollector::snapshot)s the state the way XNA's
//! `Keyboard.GetState`, `Mouse.GetState` and the window's `IsActive` report it to vanilla:
//!
//! - Keys are the SDL keycodes held, in press order. A key down adds it (a repeat changes nothing, as FNA's
//!   `KEY_DOWN` handling does); a key up removes it. Focus loss does NOT release keys (FNA only sets `IsActive`,
//!   and the user chose "match vanilla": `plans/71-input-layer.md`, "Answers after the FNA read").
//! - The wheel is cumulative: each event adds `(int)y * 120`, the whole notches of that event (measured on the installed
//!   FNA.dll, `fna_facts.md`: y 0.5 adds 0, 2.5 adds 240, -0.5 adds 0). A fraction of a notch is not kept.
//! - The mouse position is in window points, as SDL reports it; the caller applies `PlayerInput.RawMouseScale` (vanilla
//!   `Main.cs` 67827 sets it to the drawable size over the client size).
//! - Text is the committed UTF-8 since the last snapshot.
//!
//! This module has no SDL type. It does not map keycodes to `Keys`: `trs_platform` cannot depend on `trs_input`, so the
//! caller (`trs_client`) maps the keycodes with `trs_input::xna::keys_from_sdl_keycode` and drops the 0 entries.

use crate::{Event, MouseButton};

/// One notch of the wheel, in XNA's units (`WHEEL_DELTA`).
pub const WHEEL_DELTA: f32 = 120.0;

/// `MouseState` as the port reads it: the window-point position, the cumulative wheel value and the five buttons in
/// XNA's order (Left, Right, Middle, XButton1, XButton2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlatformMouse {
    pub x: i32,
    pub y: i32,
    pub scroll_wheel_value: i32,
    pub buttons: [bool; 5],
}

/// One tick's device state, as plain values.
#[derive(Clone, Debug, PartialEq)]
pub struct PlatformInput {
    /// The SDL keycodes held, in press order. 0 means SDL gave no keycode; the caller maps it to no `Keys` value.
    pub keycodes: Vec<u32>,
    pub mouse: PlatformMouse,
    /// The committed text since the previous snapshot (taken, so it is reported once).
    pub text: String,
    /// False between a focus loss and the next focus gain (`Game.IsActive`).
    pub focused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    scancode: u32,
    keycode: u32,
}

/// Folds the window's events into the state of one tick. Single-threaded, like the window.
#[derive(Debug)]
pub struct RawInputCollector {
    held: Vec<Held>,
    mouse_x: f32,
    mouse_y: f32,
    wheel: f32,
    buttons: [bool; 5],
    /// The changes of each button that came after its first one since the last snapshot. A touchpad's double tap sends a release, a
    /// press and a release at once: each must be seen by one snapshot, or the click is lost.
    later: [std::collections::VecDeque<bool>; 5],
    changed: [bool; 5],
    text: String,
    focused: bool,
}

impl Default for RawInputCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl RawInputCollector {
    /// Nothing held, the mouse at (0, 0), the wheel at 0, and the window taken as focused until it reports otherwise.
    pub fn new() -> Self {
        Self { held: Vec::new(), mouse_x: 0.0, mouse_y: 0.0, wheel: 0.0, buttons: [false; 5], later: Default::default(), changed: [false; 5], text: String::new(), focused: true }
    }

    /// Folds one event in. Events other than keys, text, mouse, wheel and focus are ignored.
    pub fn push(&mut self, e: &Event) {
        match e {
            Event::Key { scancode, keycode, pressed, repeat } => {
                if *pressed {
                    // A repeat is not a new press: FNA's key-down handler does not change the state on a repeat.
                    if !*repeat && !self.held.iter().any(|h| same_key(h, *scancode, *keycode)) {
                        self.held.push(Held { scancode: *scancode, keycode: *keycode });
                    }
                } else {
                    self.held.retain(|h| !same_key(h, *scancode, *keycode));
                }
            }
            Event::Text { utf8 } => self.text.push_str(utf8),
            Event::MouseMove { x, y, .. } => {
                self.mouse_x = *x;
                self.mouse_y = *y;
            }
            Event::MouseButton { button, pressed, x, y } => {
                self.mouse_x = *x;
                self.mouse_y = *y;
                let i = button_index(*button);
                if !self.changed[i] {
                    self.changed[i] = self.buttons[i] != *pressed;
                    self.buttons[i] = *pressed;
                } else if *self.later[i].back().unwrap_or(&self.buttons[i]) != *pressed {
                    self.later[i].push_back(*pressed);
                }
            }
            // The installed FNA.dll truncates each event's y to a whole notch before the 120 (measured, T2).
            Event::MouseWheel { dy, .. } => self.wheel += (*dy as i32) as f32 * WHEEL_DELTA,
            Event::FocusGained => self.focused = true,
            Event::FocusLost => self.focused = false,
            _ => {}
        }
    }

    /// The state now. The text is taken: a second call without new text returns an empty string.
    pub fn snapshot(&mut self) -> PlatformInput {
        let buttons = self.buttons;
        for i in 0..buttons.len() {
            let next = self.later[i].pop_front();
            self.changed[i] = next.is_some();
            self.buttons[i] = next.unwrap_or(self.buttons[i]);
        }
        PlatformInput {
            keycodes: self.held.iter().map(|h| h.keycode).collect(),
            mouse: PlatformMouse {
                x: self.mouse_x as i32,
                y: self.mouse_y as i32,
                scroll_wheel_value: self.wheel as i32,
                buttons,
            },
            text: std::mem::take(&mut self.text),
            focused: self.focused,
        }
    }
}

/// A key up or down refers to the held key with the same keycode. With no keycode (0) it falls back to the scancode,
/// so two unmapped keys held together are still told apart.
fn same_key(h: &Held, scancode: u32, keycode: u32) -> bool {
    if keycode != 0 {
        h.keycode == keycode
    } else {
        h.keycode == 0 && h.scancode == scancode
    }
}

fn button_index(b: MouseButton) -> usize {
    match b {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
        MouseButton::X1 => 3,
        MouseButton::X2 => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(keycode: u32, scancode: u32, pressed: bool, repeat: bool) -> Event {
        Event::Key { scancode, keycode, pressed, repeat }
    }

    fn wheel(dy: f32) -> Event {
        Event::MouseWheel { dx: 0.0, dy }
    }

    #[test]
    fn down_adds_and_up_removes_in_press_order() {
        let mut c = RawInputCollector::new();
        c.push(&key(0x61, 4, true, false));
        c.push(&key(0x64, 7, true, false));
        assert_eq!(c.snapshot().keycodes, vec![0x61, 0x64]);
        c.push(&key(0x61, 4, false, false));
        assert_eq!(c.snapshot().keycodes, vec![0x64]);
    }

    #[test]
    fn repeat_does_not_add_a_key_or_duplicate_it() {
        let mut c = RawInputCollector::new();
        c.push(&key(0x61, 4, true, true)); // a repeat with no first press: no change
        assert!(c.snapshot().keycodes.is_empty());
        c.push(&key(0x61, 4, true, false));
        c.push(&key(0x61, 4, true, true));
        assert_eq!(c.snapshot().keycodes, vec![0x61]);
    }

    #[test]
    fn a_key_held_across_focus_loss_stays_down() {
        let mut c = RawInputCollector::new();
        c.push(&key(0x4000_0050, 80, true, false)); // Left arrow
        c.push(&Event::FocusLost);
        let s = c.snapshot();
        assert_eq!(s.keycodes, vec![0x4000_0050]);
        assert!(!s.focused);
        // The key-up that arrives later still releases it.
        c.push(&key(0x4000_0050, 80, false, false));
        c.push(&Event::FocusGained);
        let s = c.snapshot();
        assert!(s.keycodes.is_empty());
        assert!(s.focused);
    }

    #[test]
    fn unmapped_keys_are_told_apart_by_scancode() {
        let mut c = RawInputCollector::new();
        c.push(&key(0, 200, true, false));
        c.push(&key(0, 201, true, false));
        assert_eq!(c.snapshot().keycodes, vec![0, 0]);
        c.push(&key(0, 200, false, false));
        assert_eq!(c.snapshot().keycodes, vec![0]);
    }

    #[test]
    fn wheel_integer_notches_are_120_each() {
        let mut c = RawInputCollector::new();
        c.push(&wheel(1.0));
        assert_eq!(c.snapshot().mouse.scroll_wheel_value, 120);
        c.push(&wheel(1.0));
        c.push(&wheel(-1.0));
        assert_eq!(c.snapshot().mouse.scroll_wheel_value, 120);
        c.push(&wheel(-2.0));
        assert_eq!(c.snapshot().mouse.scroll_wheel_value, -120);
    }

    #[test]
    fn wheel_fractions_of_a_notch_add_nothing_as_the_dll_does() {
        // Measured with FNA.dll and SDL3 (T2): y is truncated per event; 0.5 and -0.5 add 0, 2.5 adds 240.
        let mut c = RawInputCollector::new();
        let mut seen = Vec::new();
        for _ in 0..4 {
            c.push(&wheel(0.0625));
            seen.push(c.snapshot().mouse.scroll_wheel_value);
        }
        assert_eq!(seen, vec![0, 0, 0, 0]);
        c.push(&wheel(2.5));
        assert_eq!(c.snapshot().mouse.scroll_wheel_value, 240);
        c.push(&wheel(-0.5));
        assert_eq!(c.snapshot().mouse.scroll_wheel_value, 240);
    }

    #[test]
    fn mouse_position_and_buttons_in_xna_order() {
        let mut c = RawInputCollector::new();
        c.push(&Event::MouseMove { x: 12.9, y: 40.2, dx: 1.0, dy: 1.0 });
        c.push(&Event::MouseButton { button: MouseButton::X2, pressed: true, x: 13.0, y: 41.0 });
        c.push(&Event::MouseButton { button: MouseButton::Right, pressed: true, x: 13.0, y: 41.0 });
        c.push(&Event::MouseButton { button: MouseButton::Left, pressed: true, x: 13.0, y: 41.0 });
        c.snapshot();
        c.push(&Event::MouseButton { button: MouseButton::Right, pressed: false, x: 13.0, y: 41.0 });
        let m = c.snapshot().mouse;
        assert_eq!((m.x, m.y), (13, 41));
        assert_eq!(m.buttons, [true, false, false, false, true]);
    }

    #[test]
    fn a_double_tap_within_one_frame_is_two_clicks() {
        let mut c = RawInputCollector::new();
        let mut left = |c: &mut RawInputCollector, pressed: bool| c.push(&Event::MouseButton { button: MouseButton::Left, pressed, x: 1.0, y: 1.0 });
        left(&mut c, true);
        assert!(c.snapshot().mouse.buttons[0]);
        [false, true, false].map(|p| left(&mut c, p));
        let seen: Vec<bool> = (0..5).map(|_| c.snapshot().mouse.buttons[0]).collect();
        assert_eq!(seen, [false, true, false, false, false]);
    }

    #[test]
    fn text_is_reported_once_and_keeps_multibyte_characters() {
        let mut c = RawInputCollector::new();
        c.push(&Event::Text { utf8: "é".into() });
        c.push(&Event::Text { utf8: "中x".into() });
        let s = c.snapshot();
        assert_eq!(s.text, "é中x");
        assert_eq!(s.text.chars().count(), 3);
        assert_eq!(c.snapshot().text, "");
    }

    #[test]
    fn a_new_collector_is_focused_and_empty() {
        let mut c = RawInputCollector::default();
        assert_eq!(c.snapshot(), PlatformInput { keycodes: vec![], mouse: PlatformMouse::default(), text: String::new(), focused: true });
    }
}
