//! Plan 72, 10a.9 item 4 (2026-12-19 batch): the ingame options' Controls screen on the native client (`UIManageControls` in
//! `trs_ui::controls_screen`) over a `PlayerInputProfile` (`trs_input`) that the client holds. Memory only: the config writer is
//! 10a.12, so nothing is saved and the profile starts from the vanilla default preset each run.
//!
//! What the screen's outs do here: `Back` closes the screen (vanilla `Main.menuMode = 1127` and `IngameFancyUI.Close`);
//! `BeginRebind` starts a capture (`PlayerInput.ListenFor`): the next key of the window (Escape cancels) becomes the bind's
//! single key, and the profile's key conflicts are fixed as vanilla's `FixKeysConflict` does; `ResetToDefaults` copies one
//! settings group from the original (the default preset). The profile switch, the toggles and the sliders are owed (named in the
//! status): the screen emits them and this module records them.

use std::collections::HashMap;

use trs_input::rebinding::fix_keys_conflict;
use trs_input::xna::keys_from_sdl_keycode;
use trs_input::xna_gen::Keys;
use trs_input::enums::{InputMode as InInputMode, PresetProfiles};
use trs_input::profile::{ButtonControlMode as InButtonMode, PlayerInputProfile};
use trs_render::ui::{UiBatch, UiError};
use trs_ui::controls_screen::{ButtonControlMode, ControlsBindings, ControlsInput, ControlsScreen, ControlsTexts, ControlsValues, DashPreference, InputMode};
use trs_ui::controls_screen_c::{ControlsOut, ResetGroup};
use trs_ui::draw::{Assets, DrawInput};
use trs_ui::textdraw::TextInput;
use trs_ui::user_interface::FrameInput;

/// A profile at vanilla's default preset for every mode (`PlayerInputProfile.Initialize`, the generated reset table).
pub fn default_profile(name: &str) -> PlayerInputProfile {
    let mut p = PlayerInputProfile::new(name);
    p.initialize(PresetProfiles::Redigit, &mut |c, style, mode| trs_input::presets_gen::reset(c, style, mode));
    p
}

/// The profile's name at the start (vanilla's default preset is Redigit's Pick, `PresetProfiles.Redigit`).
pub const DEFAULT_PROFILE_NAME: &str = "Redigit's Pick";

/// The screen's texts from the caller's lookups: `Lang.menu` by its vanilla index and the text keys (`UI.Keybindings`, `UI.Back`).
pub fn texts(menu: &dyn Fn(usize) -> String, lookup: &dyn Fn(&str) -> String) -> ControlsTexts {
    ControlsTexts {
        keybindings: lookup("UI.Keybindings"),
        back: lookup("UI.Back"),
        menu_164: menu(164),
        menu_243: menu(243),
        menu_165: menu(165),
        menu_166: menu(166),
        menu_167: menu(167),
        menu_198: menu(198),
        ..Default::default()
    }
}

/// What the caller does after one out: the screen closed, or nothing that the caller must perform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlsEffect {
    None,
    /// The screen closed (`Back`); the caller sets the menu mode or the fancy UI state.
    Closed,
}

/// The client's Controls screen and the profile it edits (client-kept, memory only).
pub struct ControlsClient {
    /// `PlayerInput.CurrentProfile`.
    pub profile: PlayerInputProfile,
    /// `PlayerInput.OriginalProfiles[...]`: the preset the reset groups copy from.
    pub original: PlayerInputProfile,
    /// The open screen (`IngameFancyUI.OpenKeybinds`); `None` when closed.
    pub screen: Option<ControlsScreen>,
    /// `PlayerInput.ListeningTrigger`: the bind the next key sets, and the mode it is set in.
    pub listening: Option<(String, InputMode)>,
    /// The outs that are not performed yet (the profile switch, the toggles, the sliders), in order.
    pub owed: Vec<String>,
    /// The screen's clock: one vanilla tick (1000/60 ms) per update (the real frame clock is owed).
    clock_ms: f64,
}

impl Default for ControlsClient {
    fn default() -> Self {
        Self::new()
    }
}

/// The trs_ui mode as the profile's mode (the same five, in vanilla's order).
pub fn in_mode(m: InputMode) -> InInputMode {
    match m {
        InputMode::Keyboard => InInputMode::Keyboard,
        InputMode::KeyboardUI => InInputMode::KeyboardUI,
        InputMode::Mouse => InInputMode::Mouse,
        InputMode::XBoxGamepad => InInputMode::XBoxGamepad,
        InputMode::XBoxGamepadUI => InInputMode::XBoxGamepadUI,
    }
}

fn ui_pan(m: InButtonMode) -> ButtonControlMode {
    match m.0 {
        1 => ButtonControlMode::Click,
        2 => ButtonControlMode::OnAlways,
        3 => ButtonControlMode::OffAlways,
        _ => ButtonControlMode::Hold,
    }
}

impl ControlsClient {
    /// The default profile: vanilla's default preset for every mode (`PlayerInputProfile.Initialize`), and the original is the same.
    pub fn new() -> Self {
        let profile = default_profile(DEFAULT_PROFILE_NAME);
        let original = default_profile(DEFAULT_PROFILE_NAME);
        ControlsClient { profile, original, screen: None, listening: None, owed: Vec::new(), clock_ms: 0.0 }
    }

    pub fn is_open(&self) -> bool {
        self.screen.is_some()
    }

    /// The screen's values from the profile: the bindings of every mode (the key lists), the names, the pan modes and the
    /// thumbstick inversions (`CurrentProfile.KeyStatus` and the rest, Main.cs names).
    pub fn values(&self) -> ControlsValues {
        let mut by_mode: [HashMap<String, Vec<String>>; 5] = Default::default();
        for (idx, mode) in [InputMode::Keyboard, InputMode::KeyboardUI, InputMode::Mouse, InputMode::XBoxGamepad, InputMode::XBoxGamepadUI].into_iter().enumerate() {
            // The profile has no Mouse mode (`PlayerInputProfile.mode` panics on it): the screen's Mouse list stays empty.
            if mode == InputMode::Mouse {
                continue;
            }
            for (bind, keys) in self.profile.mode(in_mode(mode)).key_status.iter() {
                by_mode[idx].insert(bind.to_string(), keys.clone());
            }
        }
        let p = &self.profile;
        ControlsValues {
            allow_editing: p.allow_editing,
            profile_name: p.name.clone(),
            profile_show_name: p.show_name().to_string(),
            profile_names: vec![p.name.clone()],
            original_profile_names: vec![self.original.name.clone()],
            glyph_style: -1,
            dash_control: DashPreference::AllowDoubleTap,
            pan_keyboard: ui_pan(p.pan_control_keyboard),
            pan_gamepad: ui_pan(p.pan_control_gamepad),
            thumbstick_invert: [p.left_thumbstick_invert_x, p.left_thumbstick_invert_y, p.right_thumbstick_invert_x, p.right_thumbstick_invert_y],
            listening_trigger: self.listening.as_ref().map(|(b, _)| b.clone()),
            bindings: ControlsBindings { by_mode },
            sliders: Default::default(),
        }
    }

    /// `UIManageControls` is opened (`IngameFancyUI.OpenKeybinds`). The texts are the caller's localisation.
    pub fn open(&mut self, assets: &Assets, screen: [f32; 2], ui_scale: f32, texts: ControlsTexts) {
        let input = ControlsInput {
            screen,
            ui_scale,
            texts,
            our_favorite: [255, 231, 69, 255],
            values: self.values(),
            assets: assets.clone(),
            factory: None,
        };
        self.screen = Some(ControlsScreen::new(input));
        self.listening = None;
    }

    /// Closes the screen and ends any capture (`IngameFancyUI.Close` for the controls, Escape's fancy branch).
    pub fn close(&mut self) {
        self.screen = None;
        self.listening = None;
    }

    /// One frame of the screen: its update (the clicks), the outs of the update and of the draw, applied in order. Returns the
    /// effect of the outs (the screen closed or not). Nothing happens while closed.
    pub fn update(&mut self, input: &FrameInput) -> ControlsEffect {
        let Some(screen) = self.screen.as_mut() else { return ControlsEffect::None };
        let mut outs = screen.update(input);
        outs.extend(screen.take_draw_events());
        self.apply_outs(outs)
    }

    /// One frame's update from the raw mouse and clock (`FrameInput` has no default, so the caller's values are passed here).
    pub fn update_at(&mut self, mouse: [f32; 2], left: bool, right: bool) -> ControlsEffect {
        let elapsed_ms = 1000.0 / 60.0;
        self.clock_ms += elapsed_ms;
        let input = FrameInput { mouse, left, right, scroll: 0, total_ms: self.clock_ms, elapsed_ms, game_menu: false, ignore_mouse_interface: false };
        self.update(&input)
    }

    /// The screen's draw (after `update` this frame). The outs of the draw are applied by the next `update`.
    pub fn draw(&mut self, mouse: [f32; 2], left: bool, batch: &mut UiBatch) -> Result<(), UiError> {
        let Some(screen) = self.screen.as_mut() else { return Ok(()) };
        let din = DrawInput { mouse, left, trigger_left: false, ignore_mouse_interface: false, using_gamepad: false, text: TextInput { pulse: 0, mouse, glyph_time: 0.0 } };
        screen.draw(&din, batch)
    }

    /// A key press during a capture (`PlayerInput.ListenFor`): the window's keycode becomes the bind's single key in the listened
    /// mode, the conflicts are fixed (`FixKeysConflict`), and the capture ends. Escape cancels. Returns whether the key was taken.
    pub fn capture_key(&mut self, keycode: u32) -> bool {
        let Some((bind, mode)) = self.listening.clone() else { return false };
        let key = keys_from_sdl_keycode(keycode);
        if key == Keys::Escape {
            self.listening = None;
            return true;
        }
        if key == Keys::None {
            return false;
        }
        let m = in_mode(mode);
        self.profile.mode_mut(m).key_status.set(&bind, vec![key.name().to_string()]);
        fix_keys_conflict(&mut self.profile, m, &[bind.as_str()]);
        self.listening = None;
        let values = self.values();
        if let Some(screen) = self.screen.as_mut() {
            screen.set_values(values);
        }
        true
    }

    fn apply_outs(&mut self, outs: Vec<ControlsOut>) -> ControlsEffect {
        let mut effect = ControlsEffect::None;
        for o in outs {
            match o {
                ControlsOut::Back { .. } => {
                    self.close();
                    effect = ControlsEffect::Closed;
                }
                ControlsOut::BeginRebind { bind_name, input_mode } => {
                    if let Some(b) = bind_name {
                        self.listening = Some((b, input_mode));
                    }
                }
                ControlsOut::ResetToDefaults { group, input_mode, .. } => {
                    let m = in_mode(input_mode);
                    let original = self.original.clone();
                    match group {
                        ResetGroup::Gameplay => self.profile.copy_gameplay_settings_from(&original, m),
                        ResetGroup::Hotbar => self.profile.copy_hotbar_settings_from(&original, m),
                        ResetGroup::Map => self.profile.copy_map_settings_from(&original, m),
                        ResetGroup::Gamepad => self.profile.copy_gamepad_settings_from(&original, m),
                        ResetGroup::GamepadAdvanced => self.profile.copy_gamepad_advanced_settings_from(&original, m),
                    }
                    let values = self.values();
                    if let Some(screen) = self.screen.as_mut() {
                        screen.set_values(values);
                    }
                }
                other => self.owed.push(format!("{other:?}")),
            }
        }
        effect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(c: &ControlsClient, mode: InputMode, bind: &str) -> Vec<String> {
        c.values().bindings.keys(mode, bind).to_vec()
    }

    /// Plan 72, 10a.9 follow-up item 2: vanilla has one `Main.ManageControlsMenu` object for the title and the in-game options,
    /// so a bind set on one opening is the profile of the next, whichever screen opens it. The client keeps one instance
    /// (`MenuClient::controls`), and this test pins the state that is kept across close and reopen.
    #[test]
    fn one_instance_keeps_the_profile_and_the_capture_across_openings() {
        // The screen itself needs the UI textures (`open` builds it); the profile is what carries between openings, so the
        // test reads it through `values()` after a close, the way the next opening builds its screen.
        let mut c = ControlsClient::new();
        c.listening = Some(("Jump".to_string(), InputMode::Keyboard));
        assert!(c.capture_key(113), "the q key (SDL 113) is taken by the capture");
        assert!(c.listening.is_none(), "the capture ends with the key");
        c.close();
        assert_eq!(keys(&c, InputMode::Keyboard, "Jump"), vec!["Q".to_string()], "the next opening shows the kept bind");
    }

    /// The default profile is vanilla's default preset: the hotbar's first slot is the `1` key on the keyboard.
    #[test]
    fn the_default_profile_is_the_vanilla_preset() {
        let c = ControlsClient::new();
        assert_eq!(keys(&c, InputMode::Keyboard, "Hotbar1"), vec!["D1".to_string()]);
        assert!(c.listening.is_none() && !c.is_open());
    }

    /// A rebind takes the next key as the bind's single key, and ends the capture (`PlayerInput.ListenFor`).
    #[test]
    fn a_rebind_takes_the_next_key_and_ends_the_capture() {
        let mut c = ControlsClient::new();
        c.listening = Some(("Hotbar1".into(), InputMode::Keyboard));
        assert_eq!(c.values().listening_trigger.as_deref(), Some("Hotbar1"));
        assert!(c.capture_key(0x61), "the SDL keycode for 'a' is taken");
        assert_eq!(keys(&c, InputMode::Keyboard, "Hotbar1"), vec!["A".to_string()]);
        assert!(c.listening.is_none());
    }

    /// Escape cancels a rebind and keeps the old key (vanilla's capture ends with the cancel key).
    #[test]
    fn escape_cancels_a_rebind() {
        let mut c = ControlsClient::new();
        c.listening = Some(("Hotbar1".into(), InputMode::Keyboard));
        assert!(c.capture_key(27));
        assert!(c.listening.is_none());
        assert_eq!(keys(&c, InputMode::Keyboard, "Hotbar1"), vec!["D1".to_string()]);
    }

    /// No capture is running: a key is not taken.
    #[test]
    fn a_key_is_not_taken_without_a_capture() {
        let mut c = ControlsClient::new();
        assert!(!c.capture_key(0x61));
        assert_eq!(keys(&c, InputMode::Keyboard, "Hotbar1"), vec!["D1".to_string()]);
    }
}
