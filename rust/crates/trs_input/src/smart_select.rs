//! `GameInput/SmartSelectGamepadPointer.cs` 1-68 (plan 71, 9a7): the gamepad pointer that the smart cursor's tile lookup
//! uses while a gamepad drives it (`ShouldBeUsed`, `SmartSelectLookup_GetTargetTile`, `GetPointerPosition`).
//!
//! `_size` and `_center` are the values `GamePadInput` hands to `UpdateSize` and `UpdateCenter` (PlayerInput.cs
//! 1200-1220); 9a5 stores them in `InputState::smart_select_size` and `smart_select_center`, so this module reads them from
//! the state. `Main.mouseX`/`Main.mouseY`, `Main.screenPosition`, `Main.screenHeight`, `Main.SmartCursorIsUsed`,
//! `Main.GameViewMatrix.RenderZoom.X` and `Main.LocalPlayer.controlTorch` are caller values in `SmartSelectEnv`.

use crate::input_state::InputState;
use crate::lock_on::Vec2;

/// `_distUniform` (SmartSelectGamepadPointer.cs 12): the pixels per unit of the stick, per axis.
pub const DIST_UNIFORM: Vec2 = (80.0, 64.0);

/// The caller's values for the pointer (all read at call time).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmartSelectEnv {
    /// `Main.mouseX`, `Main.mouseY` (the main mouse, not `PlayerInput.MouseX`).
    pub main_mouse: (i32, i32),
    /// `Main.screenPosition`.
    pub screen_position: Vec2,
    /// `Main.screenHeight`.
    pub screen_height: i32,
    /// `Player.gravDir` of `Main.LocalPlayer` (the `player` argument of the lookup).
    pub grav_dir: f32,
    /// `Main.LocalPlayer.controlTorch`.
    pub control_torch: bool,
    /// `Main.SmartCursorIsUsed`.
    pub smart_cursor_is_used: bool,
    /// `Main.GameViewMatrix.RenderZoom.X`.
    pub render_zoom_x: f32,
}

/// `SmartSelectGamepadPointer`: the pointer over the stored size and centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmartSelectGamepadPointer {
    /// `_size`.
    pub size: Vec2,
    /// `_center`.
    pub center: Vec2,
}

impl SmartSelectGamepadPointer {
    /// The pointer with the values `GamePadInput` stored (`UpdateSize`, `UpdateCenter`).
    pub fn from_state(state: &InputState) -> Self {
        SmartSelectGamepadPointer { size: state.smart_select_size, center: state.smart_select_center }
    }

    /// `ShouldBeUsed` (SmartSelectGamepadPointer.cs 14-21): the gamepad is in use and the torch control is on; then
    /// `Main.SmartCursorIsUsed`.
    pub fn should_be_used(state: &InputState, env: &SmartSelectEnv) -> bool {
        if state.using_gamepad() && env.control_torch {
            return env.smart_cursor_is_used;
        }
        false
    }

    /// `GetPointerPosition` (53-67): the main mouse relative to the centre, scaled by the size, clamped to the unit
    /// square (the larger axis is divided down to 1), then mapped to the pixel distances of `DIST_UNIFORM`.
    pub fn get_pointer_position(&self, main_mouse: (i32, i32), render_zoom_x: f32) -> Vec2 {
        let mut vector = (
            (main_mouse.0 as f32 - self.center.0) / self.size.0,
            (main_mouse.1 as f32 - self.center.1) / self.size.1,
        );
        let mut num = vector.0.abs();
        if num < vector.1.abs() {
            num = vector.1.abs();
        }
        if num > 1.0 {
            vector = (vector.0 / num, vector.1 / num);
        }
        vector = (vector.0 * render_zoom_x, vector.1 * render_zoom_x);
        (vector.0 * DIST_UNIFORM.0 + self.center.0, vector.1 * DIST_UNIFORM.1 + self.center.1)
    }

    /// `SmartSelectLookup_GetTargetTile` (23-41): the tile under the main mouse, or under the pointer when the pointer is
    /// used. Tiles are 16 pixels; with the gravity reversed the y is measured from the bottom of the screen.
    pub fn lookup_target_tile(&self, state: &InputState, env: &SmartSelectEnv) -> (i32, i32) {
        let (mx, my) = env.main_mouse;
        let sp = env.screen_position;
        let mut tx = ((mx as f32 + sp.0) / 16.0) as i32;
        let mut ty = ((my as f32 + sp.1) / 16.0) as i32;
        if env.grav_dir == -1.0 {
            ty = ((sp.1 + env.screen_height as f32 - my as f32) / 16.0) as i32;
        }
        if Self::should_be_used(state, env) {
            // `GetPointerPosition().ToPoint()`: the components are truncated.
            let p = self.get_pointer_position(env.main_mouse, env.render_zoom_x);
            let point = (p.0 as i32, p.1 as i32);
            tx = ((point.0 as f32 + sp.0) / 16.0) as i32;
            ty = ((point.1 as f32 + sp.1) / 16.0) as i32;
            if env.grav_dir == -1.0 {
                ty = ((sp.1 + env.screen_height as f32 - point.1 as f32) / 16.0) as i32;
            }
        }
        (tx, ty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::InputMode;

    fn gamepad_state(smart_size: Vec2, smart_center: Vec2) -> InputState {
        let mut s = InputState::new();
        s.input_mode = InputMode::XBoxGamepad;
        s.smart_select_size = smart_size;
        s.smart_select_center = smart_center;
        s
    }

    fn env(main_mouse: (i32, i32), control_torch: bool, smart: bool) -> SmartSelectEnv {
        SmartSelectEnv {
            main_mouse,
            screen_position: (32.0, 64.0),
            screen_height: 600,
            grav_dir: 1.0,
            control_torch,
            smart_cursor_is_used: smart,
            render_zoom_x: 1.0,
        }
    }

    #[test]
    fn should_be_used_needs_gamepad_torch_and_smart_cursor() {
        let s = gamepad_state((400.0, 300.0), (400.0, 300.0));
        assert!(SmartSelectGamepadPointer::should_be_used(&s, &env((0, 0), true, true)));
        assert!(!SmartSelectGamepadPointer::should_be_used(&s, &env((0, 0), false, true)), "no torch control");
        assert!(!SmartSelectGamepadPointer::should_be_used(&s, &env((0, 0), true, false)), "smart cursor not used");
        let kb = InputState::new();
        assert!(!SmartSelectGamepadPointer::should_be_used(&kb, &env((0, 0), true, true)), "keyboard");
    }

    #[test]
    fn pointer_position_by_hand() {
        // Centre (400,300), size (400,300). Mouse (600,450): (200/400, 150/300) = (0.5, 0.5); max 0.5 is not above 1;
        // times the zoom 1; times (80,64) plus centre: (40 + 400, 32 + 300) = (440, 332).
        let p = SmartSelectGamepadPointer { size: (400.0, 300.0), center: (400.0, 300.0) };
        assert_eq!(p.get_pointer_position((600, 450), 1.0), (440.0, 332.0));
        // Mouse (1000,300): (600/400 = 1.5, 0); above 1, so divided by 1.5: (1, 0); (80, 0) plus centre: (480, 300).
        assert_eq!(p.get_pointer_position((1000, 300), 1.0), (480.0, 300.0));
        // The zoom scales the unit vector before the pixel distances: (1 * 0.5) * 80 + 400 = 440.
        assert_eq!(p.get_pointer_position((1000, 300), 0.5), (440.0, 300.0));
        // Zoom 0.5 on the (0.5, 0.5) case: (0.25 * 80 + 400, 0.25 * 64 + 300) = (420, 316).
        assert_eq!(p.get_pointer_position((600, 450), 0.5), (420.0, 316.0));
    }

    #[test]
    fn lookup_without_the_pointer_uses_the_main_mouse() {
        // (160,320) + (32,64) = (192,384): tile (12, 24).
        let s = gamepad_state((400.0, 300.0), (400.0, 300.0));
        let p = SmartSelectGamepadPointer::from_state(&s);
        assert_eq!(p.lookup_target_tile(&s, &env((160, 320), false, false)), (12, 24));
        // Gravity reversed: y = (64 + 600 - 320) / 16 = 344 / 16 = 21.5 -> 21.
        let mut e = env((160, 320), false, false);
        e.grav_dir = -1.0;
        assert_eq!(p.lookup_target_tile(&s, &e), (12, 21));
    }

    #[test]
    fn lookup_with_the_pointer_uses_the_pointer_position() {
        // Pointer for main mouse (600,450) is (440,332) (see the test above). Tile: x = (440 + 32)/16 = 29.5 -> 29,
        // y = (332 + 64)/16 = 24.75 -> 24.
        let s = gamepad_state((400.0, 300.0), (400.0, 300.0));
        let p = SmartSelectGamepadPointer::from_state(&s);
        assert_eq!(p.lookup_target_tile(&s, &env((600, 450), true, true)), (29, 24));
        // Gravity reversed: y = (64 + 600 - 332) / 16 = 332 / 16 = 20.75 -> 20.
        let mut e = env((600, 450), true, true);
        e.grav_dir = -1.0;
        assert_eq!(p.lookup_target_tile(&s, &e), (29, 20));
        // The same mouse without the torch control: the main mouse is used again (x = (600 + 32)/16 = 39).
        assert_eq!(p.lookup_target_tile(&s, &env((600, 450), false, true)), (39, 32));
    }
}
