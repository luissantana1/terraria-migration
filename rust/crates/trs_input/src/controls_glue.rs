//! The controls screen's out events turned into profile writes, and the values the screen reads back (plan 71, sub-step 9d1).
//!
//! The screen itself is `trs_ui::controls_screen` (8g); it writes nothing. Its out events (`trs_ui::ControlsOut`) are mirrored
//! here as plain `trs_input` types, because `trs_input` must not depend on `trs_ui`. The host maps each `trs_ui` event to the
//! mirror of the same name, field by field (the shapes below are the `trs_ui` ones, the names are the same; the enums with a
//! `trs_ui` `ButtonControlMode` use this crate's `profile::ButtonControlMode`, a number with the same four values).
//!
//! The writes are vanilla's: `UIManageControls.CreatePanel` and its click handlers (`UIManageControls.cs` 445-933 as cited on
//! each item), `PlayerInput.SetSelectedProfile` (PlayerInput.cs 716-721), and `CopyXSettingsFrom` (PlayerInputProfile.cs
//! 287-330). `Player.Settings.DashControl` and `GlyphTagHandler.GlyphStyle` are not `PlayerInput` state: they live in
//! `ControlsSettings`, which the caller owns and saves with its own config (vanilla's `Main.SaveSettings`).
//!
//! Save: vanilla writes `input profiles.json` from `PlayerInput.Save()`, which `Main.SaveSettings` calls (Main.cs 4308) after
//! `config.json` saved. [`save_settings`] is that save point: it writes the profile file on every call (the close-out
//! answer 3, 2026-12-17: "match vanilla"), not only when a change is pending.

use std::collections::HashMap;

use crate::enums::InputMode;
use crate::input_state::InputState;
use crate::player_input_profiles::InputProfiles;
use crate::profile::{ButtonControlMode, PlayerInputProfile};

/// `Player.Settings.DashPreference` (mirror of `trs_ui::DashPreference`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DashPreference {
    AllowDoubleTap,
    OnlyThroughHotkeys,
}

/// The reset buttons `sp9` to `sp13` (mirror of `trs_ui::ResetGroup`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetGroup {
    Gameplay,
    Hotbar,
    Map,
    Gamepad,
    GamepadAdvanced,
}

/// The D-pad layouts `sp1` (Snap) and `sp2` (Radial) (mirror of `trs_ui::DpadKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DpadKind {
    Snap,
    Radial,
}

/// The thumbstick invert toggles `sp14` to `sp17` (mirror of `trs_ui::Stick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stick {
    LeftX,
    LeftY,
    RightX,
    RightY,
}

/// A profile option the screen toggles (mirror of `trs_ui::ControlsOption`). The new value is worked out by the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum ControlsOption {
    /// `sp1` and `sp2`: with `enable` the four D-pad binds of the layout are set to Up, Right, Down, Left in both gamepad modes
    /// and the other layout's four are cleared; without it the layout's four are cleared (UIManageControls.cs 756-819).
    DpadLayout { which: DpadKind, enable: bool },
    /// `sp14` to `sp17`: the invert flag becomes `value` (UIManageControls.cs 555-600).
    ThumbstickInvert { stick: Stick, value: bool },
    /// `sp20`: `Player.Settings.DashControl` becomes `value` (UIManageControls.cs 653-665).
    DashControl { value: DashPreference },
    /// `sp21` (keyboard) and `sp22` (gamepad): the pan control mode becomes `value` (UIManageControls.cs 670-697).
    PanControl { gamepad: bool, value: ButtonControlMode },
    /// The glyph style button: `GlyphTagHandler.GlyphStyle` becomes `value` (-1 to 2) (UIManageControls.cs 916-920).
    GlyphStyle { value: i32 },
}

/// A slider's new setting (mirror of `trs_ui::SliderSetting`).
#[derive(Clone, Debug, PartialEq)]
pub enum SliderSetting {
    /// `sp3` to `sp8`: the dead zone is set to the bar value (UIManageControls.cs 457-503).
    Deadzone(f32),
    /// `sp18`: `HotbarRadialHoldTimeRequired` (-1 when the bar is full) (UIManageControls.cs 603-623).
    HotbarRadialHoldTime(i32),
    /// `sp19`: `InventoryMoveCD` (UIManageControls.cs 626-649).
    InventoryMoveCd(i32),
}

/// A slider write (mirror of `trs_ui::SliderChange`).
#[derive(Clone, Debug, PartialEq)]
pub struct SliderChange {
    pub bind: String,
    pub fraction: f32,
    pub setting: SliderSetting,
}

/// The out events of the screen (mirror of `trs_ui::ControlsOut`).
#[derive(Clone, Debug, PartialEq)]
pub enum ControlsOut {
    /// `Main.menuMode` and the close of the fancy UI: the host's (not a profile write), ignored here.
    Back { menu_mode: i32 },
    /// `PlayerInput.SetSelectedProfile(name)` (the next profile of `Profiles.Keys`, chosen by the screen).
    SwitchProfile { name: String },
    /// `ListenFor(bind, mode)`; `bind_name` is `None` when the profile cannot be edited (vanilla calls `ListenFor(null, mode)`).
    BeginRebind { bind_name: Option<String>, input_mode: InputMode },
    /// `CurrentProfile.Copy*SettingsFrom(OriginalProfiles[source_profile], input_mode)`.
    ResetToDefaults { group: ResetGroup, source_profile: String, input_mode: InputMode },
    ToggleOption(ControlsOption),
    /// A slider was dragged (`UIKeybindingSliderItem`): the setting with its new value.
    Slider(SliderChange),
}

/// `Player.Settings.DashControl` and `GlyphTagHandler.GlyphStyle`: the values the screen toggles that are not `PlayerInput`
/// state. The caller owns them and saves them with its config.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlsSettings {
    pub dash_control: DashPreference,
    /// -1 auto, 0 Xbox, 1 PlayStation, 2 Switch.
    pub glyph_style: i32,
}

impl Default for ControlsSettings {
    fn default() -> Self {
        ControlsSettings { dash_control: DashPreference::AllowDoubleTap, glyph_style: -1 }
    }
}

/// The current key list of each bind name, per input mode (`PlayerInput.CurrentProfile.InputModes[mode].KeyStatus`). The index
/// of a mode is its enum value (`InputMode as usize`), the same order as `trs_ui`'s `ControlsBindings`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlsBindings {
    pub by_mode: [HashMap<String, Vec<String>>; 5],
}

impl ControlsBindings {
    /// `KeyStatus[bind]` of a mode (empty when the profile has no such bind).
    pub fn keys(&self, mode: InputMode, bind: &str) -> &[String] {
        self.by_mode[mode as usize].get(bind).map(|v| v.as_slice()).unwrap_or(&[])
    }

    fn from_profile(profile: &PlayerInputProfile) -> Self {
        let mut bindings = ControlsBindings::default();
        for mode in [InputMode::Keyboard, InputMode::KeyboardUI, InputMode::XBoxGamepad, InputMode::XBoxGamepadUI] {
            if let Some(configuration) = profile.try_mode(mode) {
                for (name, keys) in configuration.key_status.iter() {
                    bindings.by_mode[mode as usize].insert(name.to_string(), keys.clone());
                }
            }
        }
        bindings
    }
}

/// The slider values of the profile (mirror of `trs_ui::SliderValues`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderValues {
    pub triggers_deadzone: f32,
    pub interface_deadzone_x: f32,
    pub left_thumbstick_deadzone_x: f32,
    pub left_thumbstick_deadzone_y: f32,
    pub right_thumbstick_deadzone_x: f32,
    pub right_thumbstick_deadzone_y: f32,
    /// `HotbarRadialHoldTimeRequired` (-1: never).
    pub hotbar_radial_hold_time: i32,
    pub inventory_move_cd: i32,
}

/// The values the screen reads (mirror of `trs_ui::ControlsValues`), refreshed each frame by [`controls_values`].
#[derive(Clone, Debug, PartialEq)]
pub struct ControlsValues {
    /// `CurrentProfile.AllowEditing`.
    pub allow_editing: bool,
    /// `CurrentProfile.Name` and `ShowName`.
    pub profile_name: String,
    pub profile_show_name: String,
    /// `Profiles.Keys` and `OriginalProfiles.Keys`, in order.
    pub profile_names: Vec<String>,
    pub original_profile_names: Vec<String>,
    pub glyph_style: i32,
    pub dash_control: DashPreference,
    pub pan_keyboard: ButtonControlMode,
    pub pan_gamepad: ButtonControlMode,
    /// `LeftThumbstickInvertX`, `LeftThumbstickInvertY`, `RightThumbstickInvertX`, `RightThumbstickInvertY`.
    pub thumbstick_invert: [bool; 4],
    /// `PlayerInput.ListeningTrigger`.
    pub listening_trigger: Option<String>,
    pub bindings: ControlsBindings,
    pub sliders: SliderValues,
}

/// `PlayerInput.SetSelectedProfile` is `InputProfiles::set_selected_profile`. The `Save` is the caller's (see [`flush`]).
/// Applies one out event to the profile state, the listen state and the caller's settings. `Back` is the host's and is
/// ignored. Profile writes set `state.profile_changed`; [`save_settings`] writes the file at the settings save point.
pub fn apply_controls_out(profiles: &mut InputProfiles, state: &mut InputState, settings: &mut ControlsSettings, out: &ControlsOut) {
    match out {
        ControlsOut::Back { .. } => {}
        ControlsOut::SwitchProfile { name } => {
            profiles.set_selected_profile(name);
            state.profile_changed = true;
        }
        ControlsOut::BeginRebind { bind_name, input_mode } => {
            // UIKeybindingListItem.OnClickMethod (UIKeybindingListItem.cs 28-40): nothing when the bind is already listened
            // for; `ListenFor(null, mode)` when the profile cannot be edited.
            if bind_name.is_none() || state.listening_trigger() != bind_name.as_deref() {
                state.listen_for(bind_name.as_deref(), *input_mode);
            }
        }
        ControlsOut::ResetToDefaults { group, source_profile, input_mode } => {
            let source = profiles
                .original_profiles
                .get(source_profile)
                .unwrap_or_else(|| panic!("OriginalProfiles has no {source_profile:?}"))
                .clone();
            let current = profiles.current_profile_mut().expect("CurrentProfile is set by initialize");
            match group {
                ResetGroup::Gameplay => current.copy_gameplay_settings_from(&source, *input_mode),
                ResetGroup::Hotbar => current.copy_hotbar_settings_from(&source, *input_mode),
                ResetGroup::Map => current.copy_map_settings_from(&source, *input_mode),
                ResetGroup::Gamepad => current.copy_gamepad_settings_from(&source, *input_mode),
                ResetGroup::GamepadAdvanced => current.copy_gamepad_advanced_settings_from(&source, *input_mode),
            }
            state.profile_changed = true;
        }
        ControlsOut::ToggleOption(option) => match option {
            // The Steam and config values are the caller's.
            ControlsOption::DashControl { value } => settings.dash_control = *value,
            ControlsOption::GlyphStyle { value } => settings.glyph_style = *value,
            other => {
                let current = profiles.current_profile_mut().expect("CurrentProfile is set by initialize");
                apply_profile_option(current, other);
                state.profile_changed = true;
            }
        },
        ControlsOut::Slider(change) => {
            let current = profiles.current_profile_mut().expect("CurrentProfile is set by initialize");
            apply_slider(current, change);
            state.profile_changed = true;
        }
    }
}

/// The profile fields the toggles write (the D-pad layouts write the key lists of both gamepad modes).
fn apply_profile_option(profile: &mut PlayerInputProfile, option: &ControlsOption) {
    match option {
        ControlsOption::DpadLayout { which, enable } => apply_dpad_layout(profile, *which, *enable),
        ControlsOption::ThumbstickInvert { stick, value } => match stick {
            Stick::LeftX => profile.left_thumbstick_invert_x = *value,
            Stick::LeftY => profile.left_thumbstick_invert_y = *value,
            Stick::RightX => profile.right_thumbstick_invert_x = *value,
            Stick::RightY => profile.right_thumbstick_invert_y = *value,
        },
        ControlsOption::PanControl { gamepad, value } => {
            if *gamepad {
                profile.pan_control_gamepad = *value;
            } else {
                profile.pan_control_keyboard = *value;
            }
        }
        ControlsOption::DashControl { .. } | ControlsOption::GlyphStyle { .. } => {}
    }
}

/// `SnapButtonClick` and `RadialButtonClick` (UIManageControls.cs 750-822). The four binds of the own layout are
/// `DpadSnap1..4` or `DpadRadial1..4`; with `enable` the other layout's four are cleared in both gamepad modes and the own
/// four are set to the D-pad buttons in order (Up, Right, Down, Left); without it the own four are cleared in both modes.
fn apply_dpad_layout(profile: &mut PlayerInputProfile, which: DpadKind, enable: bool) {
    const BUTTONS: [&str; 4] = ["DPadUp", "DPadRight", "DPadDown", "DPadLeft"];
    const MODES: [InputMode; 2] = [InputMode::XBoxGamepad, InputMode::XBoxGamepadUI];
    let (own, other) = match which {
        DpadKind::Snap => ("DpadSnap", "DpadRadial"),
        DpadKind::Radial => ("DpadRadial", "DpadSnap"),
    };
    if enable {
        for mode in MODES {
            for i in 1..=4 {
                profile.mode_mut(mode).key_status.set(&format!("{other}{i}"), Vec::new());
            }
        }
        for mode in MODES {
            for i in 1..=4 {
                profile.mode_mut(mode).key_status.set(&format!("{own}{i}"), vec![BUTTONS[i - 1].to_string()]);
            }
        }
    } else {
        for mode in MODES {
            for i in 1..=4 {
                profile.mode_mut(mode).key_status.set(&format!("{own}{i}"), Vec::new());
            }
        }
    }
}

/// The slider writes (UIManageControls.cs 457-503 for `sp3` to `sp8`, 603-623 for `sp18`, 626-649 for `sp19`). A bind and a
/// setting that do not match each other are not written.
fn apply_slider(profile: &mut PlayerInputProfile, change: &SliderChange) {
    match (change.bind.as_str(), &change.setting) {
        ("sp3", SliderSetting::Deadzone(f)) => profile.triggers_deadzone = *f,
        ("sp4", SliderSetting::Deadzone(f)) => profile.interface_deadzone_x = *f,
        ("sp5", SliderSetting::Deadzone(f)) => profile.left_thumbstick_deadzone_x = *f,
        ("sp6", SliderSetting::Deadzone(f)) => profile.left_thumbstick_deadzone_y = *f,
        ("sp7", SliderSetting::Deadzone(f)) => profile.right_thumbstick_deadzone_x = *f,
        ("sp8", SliderSetting::Deadzone(f)) => profile.right_thumbstick_deadzone_y = *f,
        ("sp18", SliderSetting::HotbarRadialHoldTime(t)) => profile.hotbar_radial_hold_time_required = *t,
        ("sp19", SliderSetting::InventoryMoveCd(n)) => profile.inventory_move_cd = *n,
        _ => {}
    }
}

/// Applies a batch of out events in order. Nothing is written here: profile writes only set `state.profile_changed`, and
/// the file is written by [`save_settings`] at vanilla's own save point (plan 71, 9d1 gap 2; the user's answer at the
/// 9f1 checkpoint: "profiles are saved on vanilla's timing").
pub fn apply_controls_outs(profiles: &mut InputProfiles, state: &mut InputState, settings: &mut ControlsSettings, outs: &[ControlsOut]) {
    for out in outs {
        apply_controls_out(profiles, state, settings, out);
    }
}

/// The settings save point, vanilla's `Main.SaveSettings` (Main.cs 4300-4308: `if (Configuration.Save()) return
/// PlayerInput.Save();`). The caller writes `config.json` first and passes whether that succeeded. As in vanilla, the
/// profile file (`PlayerInput.Save()`) is written only then, on every call, whether or not a profile change is pending;
/// with `config_saved` false nothing is written and false is returned. `profile_changed` is cleared when the write
/// succeeds (it records only the pending-change state; nothing depends on it for the write).
pub fn save_settings(profiles: &mut InputProfiles, state: &mut InputState, config_saved: bool) -> bool {
    if !config_saved {
        return false;
    }
    let saved = profiles.save();
    if saved {
        state.profile_changed = false;
    }
    saved
}

/// The values the screen reads this frame: the current profile, the settings, and the listened bind of `state`.
/// Panics before `initialize`, as vanilla's `CurrentProfile` is null then.
pub fn controls_values(profiles: &InputProfiles, settings: &ControlsSettings, state: &InputState) -> ControlsValues {
    let profile = profiles.current_profile().expect("CurrentProfile is set by initialize");
    ControlsValues {
        allow_editing: profile.allow_editing,
        profile_name: profile.name.clone(),
        profile_show_name: profile.show_name().to_string(),
        profile_names: profiles.profiles.keys(),
        original_profile_names: profiles.original_profiles.keys(),
        glyph_style: settings.glyph_style,
        dash_control: settings.dash_control,
        pan_keyboard: profile.pan_control_keyboard,
        pan_gamepad: profile.pan_control_gamepad,
        thumbstick_invert: [
            profile.left_thumbstick_invert_x,
            profile.left_thumbstick_invert_y,
            profile.right_thumbstick_invert_x,
            profile.right_thumbstick_invert_y,
        ],
        listening_trigger: state.listening_trigger().map(str::to_owned),
        bindings: ControlsBindings::from_profile(profile),
        sliders: SliderValues {
            triggers_deadzone: profile.triggers_deadzone,
            interface_deadzone_x: profile.interface_deadzone_x,
            left_thumbstick_deadzone_x: profile.left_thumbstick_deadzone_x,
            left_thumbstick_deadzone_y: profile.left_thumbstick_deadzone_y,
            right_thumbstick_deadzone_x: profile.right_thumbstick_deadzone_x,
            right_thumbstick_deadzone_y: profile.right_thumbstick_deadzone_y,
            hotbar_radial_hold_time: profile.hotbar_radial_hold_time_required,
            inventory_move_cd: profile.inventory_move_cd,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input_state::{InputEffect, InputEnv};
    use crate::player_input_profiles::PROFILE_FILE_NAME;

    /// A temp folder with an initialised `InputProfiles` (the Custom profile on the Redigit preset) and the screen's state.
    struct Fixture {
        profiles: InputProfiles,
        settings: ControlsSettings,
        state: InputState,
        dir: std::path::PathBuf,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("trs_input_9d1_glue_{}_{}", std::process::id(), name));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("temp dir");
            let mut profiles = InputProfiles::new();
            profiles.initialize(&dir);
            Fixture { profiles, settings: ControlsSettings::default(), state: InputState::new(), dir }
        }

        fn apply(&mut self, outs: &[ControlsOut]) {
            apply_controls_outs(&mut self.profiles, &mut self.state, &mut self.settings, outs);
        }

        /// The settings save point (`Main.SaveSettings` after its `config.json` write succeeded).
        fn save(&mut self) -> bool {
            save_settings(&mut self.profiles, &mut self.state, true)
        }

        fn values(&self) -> ControlsValues {
            controls_values(&self.profiles, &self.settings, &self.state)
        }

        fn file_text(&self) -> String {
            std::fs::read_to_string(self.dir.join(PROFILE_FILE_NAME)).expect("the profile file")
        }

        /// One key processed by the rebinding capture (the path `run_input_tick` takes for a listened keyboard bind).
        fn press_key_while_listening(&mut self, key: &str) -> bool {
            let mut env = InputEnv::default();
            let (profile, refs, _triggers, _locks) = self.profiles.tick_parts();
            self.state.check_rebinding_process_keyboard(profile, refs, &mut env, key)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn keys(v: &ControlsValues, mode: InputMode, bind: &str) -> Vec<String> {
        v.bindings.keys(mode, bind).to_vec()
    }

    fn s(list: &[&str]) -> Vec<String> {
        list.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn initial_values_are_the_custom_profile_on_the_redigit_preset() {
        let f = Fixture::new("initial");
        let v = f.values();
        assert_eq!(v.profile_name, "Custom");
        assert_eq!(v.profile_show_name, "Custom", "ShowName is the name unless the preset has a display name");
        assert_eq!(v.listening_trigger, None);
        // PlayerInputProfile.cs 35, 37, 57: HotbarRadialHoldTimeRequired 16, TriggersDeadzone 0.3f, InventoryMoveCD 6.
        assert_eq!(v.sliders.hotbar_radial_hold_time, 16);
        assert_eq!(v.sliders.triggers_deadzone, 0.3);
        assert_eq!(v.sliders.inventory_move_cd, 6);
        assert_eq!(v.profile_names, s(&["Redigit's Pick", "Yoraiz0r's Pick", "Console (Playstation)", "Console (Xbox)", "Custom"]));
        assert_eq!(v.original_profile_names, s(&["Redigit's Pick", "Yoraiz0r's Pick", "Console (Playstation)", "Console (Xbox)"]));
        // Redigit keyboard (PlayerInput.cs 2077-2084): MouseLeft Mouse1, MouseRight Mouse2, Jump Space, Inventory Escape.
        assert_eq!(keys(&v, InputMode::Keyboard, "MouseLeft"), s(&["Mouse1"]));
        assert_eq!(keys(&v, InputMode::Keyboard, "MouseRight"), s(&["Mouse2"]));
        assert_eq!(keys(&v, InputMode::Keyboard, "Jump"), s(&["Space"]));
        assert_eq!(keys(&v, InputMode::Keyboard, "Inventory"), s(&["Escape"]));
    }

    #[test]
    fn listen_starts_on_a_bind_and_ends_with_the_same_bind_or_a_non_editable_profile() {
        let mut f = Fixture::new("listen");
        f.apply(&[ControlsOut::BeginRebind { bind_name: Some("Jump".into()), input_mode: InputMode::Keyboard }]);
        assert_eq!(f.values().listening_trigger.as_deref(), Some("Jump"));
        assert!(f.state.currently_rebinding());
        // The same bind again: nothing changes (UIKeybindingListItem.cs 30-38: `ListeningTrigger != _keybind`).
        f.apply(&[ControlsOut::BeginRebind { bind_name: Some("Jump".into()), input_mode: InputMode::Keyboard }]);
        assert_eq!(f.values().listening_trigger.as_deref(), Some("Jump"));
        // Another bind in a gamepad mode.
        f.apply(&[ControlsOut::BeginRebind { bind_name: Some("Grapple".into()), input_mode: InputMode::XBoxGamepad }]);
        assert_eq!(f.state.listening_input_mode, InputMode::XBoxGamepad);
        assert_eq!(f.values().listening_trigger.as_deref(), Some("Grapple"));
        // A profile that cannot be edited: ListenFor(null, mode) (UIKeybindingListItem.cs 36-38).
        f.apply(&[ControlsOut::BeginRebind { bind_name: None, input_mode: InputMode::Keyboard }]);
        assert_eq!(f.values().listening_trigger, None);
    }

    #[test]
    fn a_pressed_key_becomes_the_listened_bind_and_a_conflict_resets_the_emptied_binds() {
        // Listen on MouseRight and press Escape: Escape is also Inventory, so the conflict rule (PlayerInput.cs 1570-1585)
        // empties both, and FixDerpedRebinds (1550-1568) resets them from "Redigit's Pick" (MouseRight Mouse2 at 2078,
        // Inventory Escape at 2084). The listen ends (ListenFor(null)).
        let mut f = Fixture::new("conflict");
        f.apply(&[ControlsOut::BeginRebind { bind_name: Some("MouseRight".into()), input_mode: InputMode::Keyboard }]);
        assert!(f.press_key_while_listening("Escape"), "the capture sets the navigator lock to 3, so KeyboardInput returns without processing the key");
        assert_eq!(f.values().listening_trigger, None);
        let v = f.values();
        assert_eq!(keys(&v, InputMode::Keyboard, "MouseRight"), s(&["Mouse2"]));
        assert_eq!(keys(&v, InputMode::Keyboard, "Inventory"), s(&["Escape"]));
        assert!(f.state.profile_changed, "a capture is a profile write to save");
    }

    #[test]
    fn a_second_press_of_a_listened_key_removes_it_from_the_bind() {
        let mut f = Fixture::new("second_press");
        f.apply(&[ControlsOut::BeginRebind { bind_name: Some("Jump".into()), input_mode: InputMode::Keyboard }]);
        f.press_key_while_listening("Q");
        assert_eq!(keys(&f.values(), InputMode::Keyboard, "Jump"), s(&["Q"]));
        f.apply(&[ControlsOut::BeginRebind { bind_name: Some("Jump".into()), input_mode: InputMode::Keyboard }]);
        f.press_key_while_listening("Q");
        assert!(keys(&f.values(), InputMode::Keyboard, "Jump").is_empty());
    }

    #[test]
    fn reset_to_defaults_gameplay_copies_the_gameplay_keys_and_hotbar_copies_only_the_hotbar_keys() {
        let mut f = Fixture::new("reset");
        f.apply(&[ControlsOut::BeginRebind { bind_name: Some("Jump".into()), input_mode: InputMode::Keyboard }]);
        f.press_key_while_listening("Q");
        assert_eq!(keys(&f.values(), InputMode::Keyboard, "Jump"), s(&["Q"]));
        // Hotbar copies only the hotbar keys (PlayerInputProfile.cs 298-306): Jump stays Q.
        f.apply(&[ControlsOut::ResetToDefaults { group: ResetGroup::Hotbar, source_profile: "Redigit's Pick".into(), input_mode: InputMode::Keyboard }]);
        assert_eq!(keys(&f.values(), InputMode::Keyboard, "Jump"), s(&["Q"]));
        // Gameplay copies Jump back (PlayerInputProfile.cs 287-296 includes "Jump"; the preset's Jump is Space, 2083).
        f.apply(&[ControlsOut::ResetToDefaults { group: ResetGroup::Gameplay, source_profile: "Redigit's Pick".into(), input_mode: InputMode::Keyboard }]);
        let v = f.values();
        assert_eq!(keys(&v, InputMode::Keyboard, "Jump"), s(&["Space"]));
        assert_eq!(keys(&v, InputMode::Keyboard, "MouseLeft"), s(&["Mouse1"]));
    }

    #[test]
    fn switching_the_profile_selects_it_and_the_file_names_it() {
        let mut f = Fixture::new("switch");
        assert!(f.profiles.save());
        let before = f.file_text();
        f.apply(&[ControlsOut::SwitchProfile { name: "Yoraiz0r's Pick".into() }]);
        assert!(f.save());
        let v = f.values();
        assert_eq!(v.profile_name, "Yoraiz0r's Pick");
        // The first line of the file is the selected name (PlayerInput.Save writes it first, PlayerInput.cs 770-776).
        let expected = before.replacen("\"Selected Profile\": \"Custom\"", "\"Selected Profile\": \"Yoraiz0r's Pick\"", 1);
        assert_eq!(f.file_text(), expected);
    }

    #[test]
    fn saved_file_equals_the_expected_text_after_a_deadzone_change() {
        // The Custom profile is the last profile in the file, so its TriggersDeadzone is the last occurrence of the key
        // (PlayerInputProfile.Save writes "Gamepad - TriggersDeadzone" as a float; 0.3f prints "0.3", 0.5f prints "0.5").
        let mut f = Fixture::new("saved_file");
        assert!(f.profiles.save());
        let before = f.file_text();
        f.apply(&[ControlsOut::Slider(SliderChange { bind: "sp3".into(), fraction: 0.5, setting: SliderSetting::Deadzone(0.5) })]);
        let key = "\"Gamepad - TriggersDeadzone\": 0.3";
        let at = before.rfind(key).expect("the Custom profile's trigger dead zone");
        let mut expected = before.clone();
        expected.replace_range(at..at + key.len(), "\"Gamepad - TriggersDeadzone\": 0.5");
        assert_eq!(f.file_text(), before, "the slider does not write the file: the save point does");
        assert!(f.state.profile_changed);
        assert!(f.save());
        assert_eq!(f.file_text(), expected);
        assert_eq!(f.values().sliders.triggers_deadzone, 0.5);
        assert!(!f.state.profile_changed);
    }

    #[test]
    fn save_point_writes_the_file_on_every_call_even_with_nothing_pending() {
        // Vanilla's PlayerInput.Save runs at every SaveSettings that saved config.json (Main.cs 4300-4308): no pending
        // change is needed. A hand edit of the file is overwritten, as vanilla overwrites it.
        let mut f = Fixture::new("save_every");
        assert!(f.profiles.save());
        let saved = f.file_text();
        assert!(!f.state.profile_changed, "nothing is pending");
        for _ in 0..2 {
            std::fs::write(f.dir.join(PROFILE_FILE_NAME), "{}").unwrap();
            assert!(f.save());
            assert_eq!(f.file_text(), saved, "the save point rewrites the file with the same bytes");
        }
    }

    #[test]
    fn save_point_round_trip_is_byte_equal_to_the_loaded_file() {
        let mut f = Fixture::new("save_round_trip");
        assert!(f.profiles.save());
        let original = f.file_text();
        f.profiles.load();
        assert!(f.save());
        assert_eq!(f.file_text(), original);
    }

    #[test]
    fn save_point_writes_nothing_when_config_did_not_save_and_keeps_the_change_pending() {
        let mut f = Fixture::new("save_no_config");
        assert!(f.profiles.save());
        let saved = f.file_text();
        f.apply(&[ControlsOut::Slider(SliderChange { bind: "sp4".into(), fraction: 0.1, setting: SliderSetting::Deadzone(0.1) })]);
        std::fs::write(f.dir.join(PROFILE_FILE_NAME), "{}").unwrap();
        // config.json failed: vanilla does not reach PlayerInput.Save, so nothing is written.
        assert!(!save_settings(&mut f.profiles, &mut f.state, false));
        assert_eq!(f.file_text(), "{}");
        assert!(f.state.profile_changed);
        // The next save point with config.json saved writes the file, with the pending change.
        assert!(save_settings(&mut f.profiles, &mut f.state, true));
        let after = f.file_text();
        assert_ne!(after, saved, "the slider change reached the file");
        assert_eq!(after, f.file_text());
        assert!(!f.state.profile_changed);
    }

    #[test]
    fn dpad_snap_and_radial_are_exclusive_toggles_in_both_gamepad_modes() {
        let mut f = Fixture::new("dpad");
        f.apply(&[ControlsOut::ToggleOption(ControlsOption::DpadLayout { which: DpadKind::Snap, enable: true })]);
        let v = f.values();
        // SnapButtonClick (UIManageControls.cs 768-783): the radial binds are cleared, the snap binds set in order.
        assert_eq!(keys(&v, InputMode::XBoxGamepad, "DpadSnap1"), s(&["DPadUp"]));
        assert_eq!(keys(&v, InputMode::XBoxGamepad, "DpadSnap4"), s(&["DPadLeft"]));
        assert_eq!(keys(&v, InputMode::XBoxGamepadUI, "DpadSnap2"), s(&["DPadRight"]));
        assert_eq!(keys(&v, InputMode::XBoxGamepadUI, "DpadSnap3"), s(&["DPadDown"]));
        assert!(keys(&v, InputMode::XBoxGamepad, "DpadRadial1").is_empty());
        assert!(keys(&v, InputMode::XBoxGamepadUI, "DpadRadial4").is_empty());
        // RadialButtonClick (804-819): the snap binds are cleared and the radial binds set.
        f.apply(&[ControlsOut::ToggleOption(ControlsOption::DpadLayout { which: DpadKind::Radial, enable: true })]);
        let v = f.values();
        assert_eq!(keys(&v, InputMode::XBoxGamepad, "DpadRadial1"), s(&["DPadUp"]));
        assert_eq!(keys(&v, InputMode::XBoxGamepadUI, "DpadRadial4"), s(&["DPadLeft"]));
        assert!(keys(&v, InputMode::XBoxGamepad, "DpadSnap1").is_empty());
        assert!(keys(&v, InputMode::XBoxGamepadUI, "DpadSnap2").is_empty());
        // Turning the radial layout off clears only its own binds (RadialButtonClick's first branch, 792-802).
        f.apply(&[ControlsOut::ToggleOption(ControlsOption::DpadLayout { which: DpadKind::Radial, enable: false })]);
        let v = f.values();
        assert!(keys(&v, InputMode::XBoxGamepad, "DpadRadial1").is_empty());
        assert!(keys(&v, InputMode::XBoxGamepadUI, "DpadRadial3").is_empty());
        assert!(keys(&v, InputMode::XBoxGamepad, "DpadSnap1").is_empty());
    }

    #[test]
    fn thumbstick_invert_and_pan_control_toggles_write_their_profile_fields() {
        let mut f = Fixture::new("toggles");
        let pan_gamepad_before = f.values().pan_gamepad;
        f.apply(&[ControlsOut::ToggleOption(ControlsOption::ThumbstickInvert { stick: Stick::LeftX, value: true })]);
        assert_eq!(f.values().thumbstick_invert, [true, false, false, false]);
        f.apply(&[ControlsOut::ToggleOption(ControlsOption::ThumbstickInvert { stick: Stick::RightY, value: true })]);
        assert_eq!(f.values().thumbstick_invert, [true, false, false, true]);
        f.apply(&[ControlsOut::ToggleOption(ControlsOption::ThumbstickInvert { stick: Stick::LeftX, value: false })]);
        assert_eq!(f.values().thumbstick_invert, [false, false, false, true]);
        f.apply(&[ControlsOut::ToggleOption(ControlsOption::PanControl { gamepad: false, value: ButtonControlMode::CLICK })]);
        let v = f.values();
        assert_eq!(v.pan_keyboard, ButtonControlMode::CLICK, "sp21 is the keyboard pan");
        assert_eq!(v.pan_gamepad, pan_gamepad_before, "the gamepad pan is not touched");
    }

    #[test]
    fn dash_and_glyph_change_the_caller_settings_and_no_profile() {
        let mut f = Fixture::new("settings");
        f.apply(&[
            ControlsOut::ToggleOption(ControlsOption::DashControl { value: DashPreference::OnlyThroughHotkeys }),
            ControlsOut::ToggleOption(ControlsOption::GlyphStyle { value: 2 }),
        ]);
        let v = f.values();
        assert_eq!(v.dash_control, DashPreference::OnlyThroughHotkeys);
        assert_eq!(v.glyph_style, 2);
        assert!(!f.state.profile_changed, "Player.Settings and GlyphTagHandler are not saved in input profiles.json");
    }

    #[test]
    fn each_slider_writes_its_profile_field() {
        let mut f = Fixture::new("sliders");
        let dz = |bind: &str, value: f32| ControlsOut::Slider(SliderChange { bind: bind.into(), fraction: value, setting: SliderSetting::Deadzone(value) });
        f.apply(&[dz("sp3", 0.5), dz("sp4", 0.1), dz("sp5", 0.2), dz("sp6", 0.3), dz("sp7", 0.6), dz("sp8", 0.7)]);
        let v = f.values().sliders;
        assert_eq!(
            [v.triggers_deadzone, v.interface_deadzone_x, v.left_thumbstick_deadzone_x, v.left_thumbstick_deadzone_y, v.right_thumbstick_deadzone_x, v.right_thumbstick_deadzone_y],
            [0.5, 0.1, 0.2, 0.3, 0.6, 0.7]
        );
        f.apply(&[ControlsOut::Slider(SliderChange { bind: "sp18".into(), fraction: 1.0, setting: SliderSetting::HotbarRadialHoldTime(-1) })]);
        assert_eq!(f.values().sliders.hotbar_radial_hold_time, -1, "sp18 full is -1 (never)");
        f.apply(&[ControlsOut::Slider(SliderChange { bind: "sp19".into(), fraction: 0.5, setting: SliderSetting::InventoryMoveCd(8) })]);
        assert_eq!(f.values().sliders.inventory_move_cd, 8);
        assert!(f.state.profile_changed, "a slider is a profile write: the file waits for the save point");
        assert!(f.save());
        assert!(!f.state.profile_changed, "the save point wrote the file and cleared the flag");
    }

    #[test]
    fn back_writes_nothing() {
        let mut f = Fixture::new("back");
        let before = f.values();
        f.apply(&[ControlsOut::Back { menu_mode: 1127 }]);
        assert_eq!(f.values(), before);
        assert!(!f.state.profile_changed);
    }

    #[test]
    fn a_gamepad_capture_is_queued_as_a_binding_change_and_a_sound() {
        let mut f = Fixture::new("gamepad_capture");
        f.apply(&[ControlsOut::BeginRebind { bind_name: Some("Jump".into()), input_mode: InputMode::XBoxGamepad }]);
        let mut env = InputEnv::default();
        let (profile, refs, _t, _l) = f.profiles.tick_parts();
        assert!(f.state.check_rebinding_process_gamepad(profile, refs, &mut env, "A"));
        assert_eq!(keys(&f.values(), InputMode::XBoxGamepad, "Jump"), s(&["A"]));
        assert_eq!(env.effects, vec![InputEffect::PlaySound(12), InputEffect::BindingChange]);
        assert_eq!(f.values().listening_trigger, None);
    }
}

#[cfg(test)]
mod map_reset_tests {
    use super::*;

    #[test]
    fn reset_map_copies_the_map_keys_only() {
        // CopyMapSettingsFrom (PlayerInputProfile.cs 308-316) copies the six map keys; the copy source is the Redigit original.
        let mut profiles = InputProfiles::new();
        let dir = std::env::temp_dir().join(format!("trs_input_9d1_map_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        profiles.initialize(&dir);
        let mut settings = ControlsSettings::default();
        let mut state = InputState::new();
        let source = profiles.original_profiles.get("Redigit's Pick").unwrap().clone();
        let source_zoom = source.mode(InputMode::Keyboard).key_status["MapZoomIn"].clone();
        profiles.current_profile_mut().unwrap().mode_mut(InputMode::Keyboard).key_status.set("MapZoomIn", vec!["Q".into()]);
        profiles.current_profile_mut().unwrap().mode_mut(InputMode::Keyboard).key_status.set("Jump", vec!["Q".into()]);
        apply_controls_outs(
            &mut profiles,
            &mut state,
            &mut settings,
            &[ControlsOut::ResetToDefaults { group: ResetGroup::Map, source_profile: "Redigit's Pick".into(), input_mode: InputMode::Keyboard }],
        );
        let v = controls_values(&profiles, &settings, &state);
        assert_eq!(v.bindings.keys(InputMode::Keyboard, "MapZoomIn"), source_zoom.as_slice());
        assert_eq!(v.bindings.keys(InputMode::Keyboard, "Jump"), ["Q".to_string()], "Jump is not a map key");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
