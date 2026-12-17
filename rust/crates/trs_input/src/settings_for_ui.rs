//! `PlayerInput.SettingsForUI` (PlayerInput.cs 27-146 in pristine): the current cursor mode, the frame counter since the
//! last mouse mode, and the rules that read them for the UI hints, the gamepad cursor and the highlights (plan 71, 9a4a).
//!
//! `SteamDeckIsUsed` is `UseSteamDeckIfPossible`, which stays false in 1.0 (plan 71, decision D3). Every branch that
//! tests it is folded to its false arm, and each folded rule says so in its doc line. The C# expression is cited there,
//! so a reader can compare it with the source.
//!
//! The rules take the flags they read as arguments (the mode and the caller's `Main` values) and do not hold a
//! reference to `InputState`: `InputState` owns this struct and calls it with its own values.

use crate::enums::CursorMode;

/// `SettingsForUI`: the cursor mode and the counter of frames since the last mouse mode.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsForUI {
    /// `CurrentCursorMode` (default 0, `CursorMode.Mouse`).
    pub current_cursor_mode: CursorMode,
    /// `FramesSinceLastTimeInMouseMode` (C# `int`, wrapping on overflow as unchecked code does).
    pub frames_since_last_time_in_mouse_mode: i32,
}

impl Default for SettingsForUI {
    fn default() -> Self {
        SettingsForUI {
            current_cursor_mode: CursorMode::Mouse,
            frames_since_last_time_in_mouse_mode: 0,
        }
    }
}

impl SettingsForUI {
    /// `ShowGamepadHints`: `if (!UsingGamepad) return SteamDeckIsUsed; return true;`, with the Deck false, is `UsingGamepad`.
    pub fn show_gamepad_hints(&self, using_gamepad: bool) -> bool {
        using_gamepad
    }

    /// `AllowSecondaryGamepadAim`: `if (CurrentCursorMode != Gamepad) return !SteamDeckIsUsed; return true;`. With the
    /// Deck false both arms are true, so the rule is always true in 1.0.
    pub fn allow_secondary_gamepad_aim(&self) -> bool {
        true
    }

    /// `PushEquipmentAreaUp`: `if (UsingGamepad && !SteamDeckIsUsed) { if (!showFrameRate) return !GamepadDisableInstructionsDisplay; return true; } return false;`
    /// With the Deck false, the `&& !SteamDeckIsUsed` term is true.
    pub fn push_equipment_area_up(
        &self,
        using_gamepad: bool,
        show_frame_rate: bool,
        gamepad_disable_instructions_display: bool,
    ) -> bool {
        if using_gamepad {
            if !show_frame_rate {
                return !gamepad_disable_instructions_display;
            }
            return true;
        }
        false
    }

    /// `ShowGamepadCursor`: `if (ControllerHousingCursorActive) return true; if (!SteamDeckIsUsed) return UsingGamepad;`
    /// (the Deck arm, `CurrentCursorMode == Gamepad`, is not ported).
    pub fn show_gamepad_cursor(&self, controller_housing_cursor_active: bool, using_gamepad: bool) -> bool {
        if controller_housing_cursor_active {
            return true;
        }
        using_gamepad
    }

    /// `HighlightThingsForMouse`: `if (UsingGamepadUI) return CurrentCursorMode == Mouse; return true;`
    pub fn highlight_things_for_mouse(&self, using_gamepad_ui: bool) -> bool {
        if using_gamepad_ui {
            return self.current_cursor_mode == CursorMode::Mouse;
        }
        true
    }

    /// `PreventHighlightsForGamepad`: `FramesSinceLastTimeInMouseMode == 0`.
    pub fn prevent_highlights_for_gamepad(&self) -> bool {
        self.frames_since_last_time_in_mouse_mode == 0
    }

    /// `SetCursorMode`: `if (!DebugOptions.ForceGamepad || cursorMode != Mouse)` sets the mode, and a Mouse mode resets the counter.
    pub fn set_cursor_mode(&mut self, cursor_mode: CursorMode, force_gamepad: bool) {
        if !force_gamepad || cursor_mode != CursorMode::Mouse {
            self.current_cursor_mode = cursor_mode;
            if self.current_cursor_mode == CursorMode::Mouse {
                self.frames_since_last_time_in_mouse_mode = 0;
            }
        }
    }

    /// `UpdateCounters`: `if (CurrentCursorMode != Mouse) FramesSinceLastTimeInMouseMode++;`
    pub fn update_counters(&mut self) {
        if self.current_cursor_mode != CursorMode::Mouse {
            self.frames_since_last_time_in_mouse_mode = self.frames_since_last_time_in_mouse_mode.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_mouse_with_zero_frames() {
        let s = SettingsForUI::default();
        assert_eq!(s.current_cursor_mode, CursorMode::Mouse);
        assert_eq!(s.frames_since_last_time_in_mouse_mode, 0);
        assert!(s.prevent_highlights_for_gamepad());
    }

    #[test]
    fn show_gamepad_hints_follows_using_gamepad() {
        let s = SettingsForUI::default();
        assert!(!s.show_gamepad_hints(false));
        assert!(s.show_gamepad_hints(true));
    }

    #[test]
    fn allow_secondary_gamepad_aim_is_always_true_without_the_deck() {
        let mut s = SettingsForUI::default();
        assert!(s.allow_secondary_gamepad_aim());
        s.set_cursor_mode(CursorMode::Gamepad, false);
        assert!(s.allow_secondary_gamepad_aim());
    }

    #[test]
    fn push_equipment_area_up_table() {
        // (using_gamepad, show_frame_rate, gamepad_disable_instructions_display) -> expected
        let cases = [
            ((false, false, false), false),
            ((false, true, true), false),
            ((true, false, false), true),
            ((true, false, true), false),
            ((true, true, false), true),
            ((true, true, true), true),
        ];
        let s = SettingsForUI::default();
        for ((using, frame_rate, disable), expected) in cases {
            assert_eq!(s.push_equipment_area_up(using, frame_rate, disable), expected, "{using} {frame_rate} {disable}");
        }
    }

    #[test]
    fn show_gamepad_cursor_table() {
        let s = SettingsForUI::default();
        for housing in [false, true] {
            for using in [false, true] {
                assert_eq!(s.show_gamepad_cursor(housing, using), housing || using);
            }
        }
    }

    #[test]
    fn highlight_things_for_mouse_needs_mouse_mode_only_in_gamepad_ui() {
        let mut s = SettingsForUI::default();
        assert!(s.highlight_things_for_mouse(false));
        assert!(s.highlight_things_for_mouse(true), "mouse cursor mode: highlights on");
        s.set_cursor_mode(CursorMode::Gamepad, false);
        assert!(!s.highlight_things_for_mouse(true), "gamepad cursor mode in the gamepad UI: off");
        assert!(s.highlight_things_for_mouse(false), "outside the gamepad UI: always on");
    }

    #[test]
    fn set_cursor_mode_with_force_gamepad_ignores_mouse_only() {
        let mut s = SettingsForUI::default();
        s.set_cursor_mode(CursorMode::Gamepad, true);
        assert_eq!(s.current_cursor_mode, CursorMode::Gamepad);
        s.frames_since_last_time_in_mouse_mode = 5;
        s.set_cursor_mode(CursorMode::Mouse, true);
        assert_eq!(s.current_cursor_mode, CursorMode::Gamepad, "forced gamepad ignores a mouse request");
        assert_eq!(s.frames_since_last_time_in_mouse_mode, 5, "and keeps the counter");
    }

    #[test]
    fn set_cursor_mode_mouse_resets_the_counter_and_gamepad_does_not() {
        let mut s = SettingsForUI::default();
        s.set_cursor_mode(CursorMode::Gamepad, false);
        s.update_counters();
        s.update_counters();
        assert_eq!(s.frames_since_last_time_in_mouse_mode, 2);
        s.set_cursor_mode(CursorMode::Gamepad, false);
        assert_eq!(s.frames_since_last_time_in_mouse_mode, 2, "a gamepad request leaves the counter alone");
        s.set_cursor_mode(CursorMode::Mouse, false);
        assert_eq!(s.frames_since_last_time_in_mouse_mode, 0);
    }

    #[test]
    fn update_counters_counts_only_outside_mouse_mode_and_wraps() {
        let mut s = SettingsForUI::default();
        s.update_counters();
        assert_eq!(s.frames_since_last_time_in_mouse_mode, 0, "mouse mode: no count");
        s.set_cursor_mode(CursorMode::Gamepad, false);
        s.update_counters();
        assert_eq!(s.frames_since_last_time_in_mouse_mode, 1);
        s.frames_since_last_time_in_mouse_mode = i32::MAX;
        s.update_counters();
        assert_eq!(s.frames_since_last_time_in_mouse_mode, i32::MIN, "unchecked int add, as C# compiles it");
    }
}
