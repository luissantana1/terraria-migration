//! `PlayerInputProfile` (plan 71, 9a3a; `pristine/Terraria/GameInput/PlayerInputProfile.cs` 1-367) and
//! `ButtonControlMode` (`pristine/Terraria/ButtonControlMode.cs` 1-9): one named profile of the input settings, with its
//! four key tables (`InputModes`), the gamepad and stick settings, the load and save of one entry of
//! `input profiles.json`, the copy helpers and the D-pad checks.
//!
//! Dependencies that belong to later sub-steps are passed in, not guessed:
//! - `PlayerInput.OriginalProfiles` (a `Dictionary<string, PlayerInputProfile>` filled by `PlayerInput.Initialize`,
//!   9a3b) is the `originals` argument of `load`, `conditional_add_profile` and `conditional_add`;
//! - `PlayerInput.Reset(keyConfig, style, mode)` (the presets, 9a3b) is the `reset` argument of `initialize`.
//!
//! The four modes are kept in the order of C#'s `Dictionary` literal (Keyboard, KeyboardUI, XBoxGamepad,
//! XBoxGamepadUI), which is the order `Initialize` visits them in.

use crate::enums::{InputMode, PresetProfiles};
use crate::key_config::KeyConfiguration;
use crate::preferences::Value;
use crate::triggers::OrderedMap;

/// `ButtonControlMode`: how a pan button is read. The C# enum is an `int`; a file can hold any number, and the port keeps
/// the number as it is (`(ButtonControlMode)(long)` does not check the range).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonControlMode(pub i64);

impl ButtonControlMode {
    pub const HOLD: ButtonControlMode = ButtonControlMode(0);
    pub const CLICK: ButtonControlMode = ButtonControlMode(1);
    pub const ON_ALWAYS: ButtonControlMode = ButtonControlMode(2);
    pub const OFF_ALWAYS: ButtonControlMode = ButtonControlMode(3);
}

/// The profile every migration of old files copies from (`PlayerInput.OriginalProfiles["Redigit's Pick"]`).
pub const MIGRATION_SOURCE: &str = "Redigit's Pick";

/// The version written by `Save` (`Last Launched Version`).
pub const SAVED_VERSION: i64 = 326;

/// Why a profile could not be loaded: the C# code throws (an `InvalidCastException`, a `KeyNotFoundException`, or an
/// `ArgumentOutOfRangeException`), and `Load` does not catch it. The entries read before the failure stay applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileError {
    pub key: String,
    pub reason: &'static str,
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "input profile entry {:?}: {}", self.key, self.reason)
    }
}

fn err(key: &str, reason: &'static str) -> ProfileError {
    ProfileError { key: key.to_string(), reason }
}

/// `(long)value`.
fn as_long(v: &Value, key: &str) -> Result<i64, ProfileError> {
    match v {
        Value::Int(i) => Ok(*i),
        _ => Err(err(key, "expected an integer")),
    }
}

/// `(double)value`, the type of every float in the file.
fn as_double(v: &Value, key: &str) -> Result<f64, ProfileError> {
    match v {
        Value::Float(f) => Ok(*f),
        _ => Err(err(key, "expected a number with a fraction")),
    }
}

/// `(bool)value`.
fn as_bool(v: &Value, key: &str) -> Result<bool, ProfileError> {
    match v {
        Value::Bool(b) => Ok(*b),
        _ => Err(err(key, "expected a boolean")),
    }
}

/// `(JObject)value`: a nested object.
fn as_object<'a>(v: &'a Value, key: &str) -> Result<&'a OrderedMap<Value>, ProfileError> {
    match v {
        Value::Object(map) => Ok(map),
        _ => Err(err(key, "expected an object")),
    }
}

/// `JsonConvert.DeserializeObject<Dictionary<string, List<string>>>`: an object of arrays of strings.
pub fn bindings_from_value(v: &OrderedMap<Value>, key: &str) -> Result<OrderedMap<Vec<String>>, ProfileError> {
    let mut out: OrderedMap<Vec<String>> = OrderedMap::new();
    for (name, list) in v.iter() {
        let Value::Array(items) = list else { return Err(err(key, "expected a list of key names")) };
        let mut names = Vec::with_capacity(items.len());
        for item in items {
            match item {
                Value::Str(s) => names.push(s.clone()),
                _ => return Err(err(key, "expected a key name")),
            }
        }
        out.set(name, names);
    }
    Ok(out)
}

/// The bindings as the file holds them: an object of arrays of strings, in order.
pub fn bindings_to_value(b: &OrderedMap<Vec<String>>) -> Value {
    let mut out: OrderedMap<Value> = OrderedMap::new();
    for (name, keys) in b.iter() {
        out.set(name, Value::Array(keys.iter().map(|k| Value::Str(k.clone())).collect()));
    }
    Value::Object(out)
}

/// `PlayerInputProfile`.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerInputProfile {
    /// `InputModes`: one key table per mode, in insertion order.
    input_modes: Vec<(InputMode, KeyConfiguration)>,
    pub name: String,
    pub allow_editing: bool,
    /// `HotbarRadialHoldTimeRequired`; -1 turns the radial hotbar off.
    pub hotbar_radial_hold_time_required: i32,
    pub triggers_deadzone: f32,
    pub interface_deadzone_x: f32,
    pub left_thumbstick_deadzone_x: f32,
    pub left_thumbstick_deadzone_y: f32,
    pub right_thumbstick_deadzone_x: f32,
    pub right_thumbstick_deadzone_y: f32,
    pub left_thumbstick_invert_x: bool,
    pub left_thumbstick_invert_y: bool,
    pub right_thumbstick_invert_x: bool,
    pub right_thumbstick_invert_y: bool,
    pub inventory_move_cd: i32,
    pub pan_control_keyboard: ButtonControlMode,
    pub pan_control_gamepad: ButtonControlMode,
}

impl PlayerInputProfile {
    /// `new PlayerInputProfile(name)` with vanilla's field initialisers. The key tables are empty until `initialize`.
    pub fn new(name: &str) -> Self {
        PlayerInputProfile {
            input_modes: vec![
                (InputMode::Keyboard, KeyConfiguration::new()),
                (InputMode::KeyboardUI, KeyConfiguration::new()),
                (InputMode::XBoxGamepad, KeyConfiguration::new()),
                (InputMode::XBoxGamepadUI, KeyConfiguration::new()),
            ],
            name: name.to_string(),
            allow_editing: true,
            hotbar_radial_hold_time_required: 16,
            triggers_deadzone: 0.3,
            interface_deadzone_x: 0.2,
            left_thumbstick_deadzone_x: 0.25,
            left_thumbstick_deadzone_y: 0.4,
            right_thumbstick_deadzone_x: 0.0,
            right_thumbstick_deadzone_y: 0.0,
            left_thumbstick_invert_x: false,
            left_thumbstick_invert_y: false,
            right_thumbstick_invert_x: false,
            right_thumbstick_invert_y: false,
            inventory_move_cd: 6,
            pan_control_keyboard: ButtonControlMode::HOLD,
            pan_control_gamepad: ButtonControlMode::ON_ALWAYS,
        }
    }

    /// `InputModes.TryGetValue(mode)`: `None` for a mode with no table (`Mouse`).
    pub fn try_mode(&self, mode: InputMode) -> Option<&KeyConfiguration> {
        self.input_modes.iter().find(|(m, _)| *m == mode).map(|(_, kc)| kc)
    }

    /// `InputModes[mode]`. Panics when the mode is not one of the four (as the C# indexer throws).
    pub fn mode(&self, mode: InputMode) -> &KeyConfiguration {
        &self.input_modes.iter().find(|(m, _)| *m == mode).unwrap_or_else(|| panic!("no input mode {mode:?}")).1
    }

    /// `InputModes[mode]`, mutable.
    pub fn mode_mut(&mut self, mode: InputMode) -> &mut KeyConfiguration {
        &mut self.input_modes.iter_mut().find(|(m, _)| *m == mode).unwrap_or_else(|| panic!("no input mode {mode:?}")).1
    }

    /// `ShowName`.
    pub fn show_name(&self) -> &str {
        &self.name
    }

    /// `HotbarAllowsRadial`.
    pub fn hotbar_allows_radial(&self) -> bool {
        self.hotbar_radial_hold_time_required != -1
    }

    /// `Initialize(style)`: for each mode, `SetupKeys` and then the preset through `reset` (`PlayerInput.Reset`).
    pub fn initialize(&mut self, style: PresetProfiles, reset: &mut dyn FnMut(&mut KeyConfiguration, PresetProfiles, InputMode)) {
        for (mode, kc) in self.input_modes.iter_mut() {
            kc.setup_keys();
            reset(kc, style, *mode);
        }
    }

    /// `Load(dict)`: reads the four key tables, applies the migrations for files older than versions 190, 218, 227 and
    /// 265 (copies from `originals[MIGRATION_SOURCE]`), then the `Settings` object. Returns `Ok` when every entry read.
    pub fn load(&mut self, dict: &OrderedMap<Value>, originals: &OrderedMap<PlayerInputProfile>) -> Result<(), ProfileError> {
        // `int num = 0; num = (int)(long)value;`: the cast truncates like C#'s unchecked conversion.
        let mut num: i32 = 0;
        if let Some(v) = dict.get("Last Launched Version") {
            num = as_long(v, "Last Launched Version")? as i32;
        }
        self.read_mode(dict, "Mouse And Keyboard", InputMode::Keyboard)?;
        self.read_mode(dict, "Gamepad", InputMode::XBoxGamepad)?;
        self.read_mode(dict, "Mouse And Keyboard UI", InputMode::KeyboardUI)?;
        self.read_mode(dict, "Gamepad UI", InputMode::XBoxGamepadUI)?;

        if num < 190 {
            for key in ["ViewZoomIn", "ViewZoomOut"] {
                let list = original_bindings(originals, InputMode::Keyboard, key)?;
                self.mode_mut(InputMode::Keyboard).key_status.set(key, list);
            }
        }
        if num < 218 {
            let list = original_bindings(originals, InputMode::Keyboard, "ToggleCreativeMenu")?;
            self.mode_mut(InputMode::Keyboard).key_status.set("ToggleCreativeMenu", list);
        }
        if num < 227 {
            let list = self
                .mode_mut(InputMode::KeyboardUI)
                .key_status
                .get_mut("MouseLeft")
                .ok_or_else(|| err("MouseLeft", "no such trigger"))?;
            if !list.iter().any(|k| k == "Mouse1") {
                list.push("Mouse1".to_string());
            }
        }
        if num < 265 {
            for key in ["Loadout1", "Loadout2", "Loadout3", "ToggleCameraMode"] {
                let list = original_bindings(originals, InputMode::Keyboard, key)?;
                self.mode_mut(InputMode::Keyboard).key_status.set(key, list);
            }
        }

        if let Some(v) = dict.get("Settings") {
            let s = as_object(v, "Settings")?;
            if let Some(v) = s.get("Edittable") {
                self.allow_editing = as_bool(v, "Edittable")?;
            }
            if let Some(v) = s.get("Gamepad - HotbarRadialHoldTime") {
                self.hotbar_radial_hold_time_required = as_long(v, "Gamepad - HotbarRadialHoldTime")? as i32;
            }
            if let Some(v) = s.get("Gamepad - LeftThumbstickDeadzoneX") {
                self.left_thumbstick_deadzone_x = as_double(v, "Gamepad - LeftThumbstickDeadzoneX")? as f32;
            }
            if let Some(v) = s.get("Gamepad - LeftThumbstickDeadzoneY") {
                self.left_thumbstick_deadzone_y = as_double(v, "Gamepad - LeftThumbstickDeadzoneY")? as f32;
            }
            if let Some(v) = s.get("Gamepad - RightThumbstickDeadzoneX") {
                self.right_thumbstick_deadzone_x = as_double(v, "Gamepad - RightThumbstickDeadzoneX")? as f32;
            }
            if let Some(v) = s.get("Gamepad - RightThumbstickDeadzoneY") {
                self.right_thumbstick_deadzone_y = as_double(v, "Gamepad - RightThumbstickDeadzoneY")? as f32;
            }
            if let Some(v) = s.get("Gamepad - LeftThumbstickInvertX") {
                self.left_thumbstick_invert_x = as_bool(v, "Gamepad - LeftThumbstickInvertX")?;
            }
            if let Some(v) = s.get("Gamepad - LeftThumbstickInvertY") {
                self.left_thumbstick_invert_y = as_bool(v, "Gamepad - LeftThumbstickInvertY")?;
            }
            if let Some(v) = s.get("Gamepad - RightThumbstickInvertX") {
                self.right_thumbstick_invert_x = as_bool(v, "Gamepad - RightThumbstickInvertX")?;
            }
            if let Some(v) = s.get("Gamepad - RightThumbstickInvertY") {
                self.right_thumbstick_invert_y = as_bool(v, "Gamepad - RightThumbstickInvertY")?;
            }
            if let Some(v) = s.get("Gamepad - TriggersDeadzone") {
                self.triggers_deadzone = as_double(v, "Gamepad - TriggersDeadzone")? as f32;
            }
            if let Some(v) = s.get("Gamepad - InterfaceDeadzoneX") {
                self.interface_deadzone_x = as_double(v, "Gamepad - InterfaceDeadzoneX")? as f32;
            }
            if let Some(v) = s.get("Gamepad - PanControl") {
                self.pan_control_gamepad = ButtonControlMode(as_long(v, "Gamepad - PanControl")?);
            }
            if let Some(v) = s.get("Mouse And Keyboard - PanControl") {
                self.pan_control_keyboard = ButtonControlMode(as_long(v, "Mouse And Keyboard - PanControl")?);
            }
            if let Some(v) = s.get("Gamepad - InventoryMoveCD") {
                self.inventory_move_cd = as_long(v, "Gamepad - InventoryMoveCD")? as i32;
            }
        }
        Ok(())
    }

    fn read_mode(&mut self, dict: &OrderedMap<Value>, key: &str, mode: InputMode) -> Result<(), ProfileError> {
        if let Some(v) = dict.get(key) {
            let bindings = bindings_from_value(as_object(v, key)?, key)?;
            self.mode_mut(mode).read_preferences(&bindings);
        }
        Ok(())
    }

    /// `Save()`: the object `input profiles.json` holds for this profile, in vanilla's order.
    pub fn save(&self) -> OrderedMap<Value> {
        let mut dict: OrderedMap<Value> = OrderedMap::new();
        let mut settings: OrderedMap<Value> = OrderedMap::new();
        dict.add("Last Launched Version", Value::Int(SAVED_VERSION));
        settings.add("Edittable", Value::Bool(self.allow_editing));
        settings.add("Gamepad - HotbarRadialHoldTime", Value::Int(self.hotbar_radial_hold_time_required as i64));
        settings.add("Gamepad - LeftThumbstickDeadzoneX", Value::Single(self.left_thumbstick_deadzone_x));
        settings.add("Gamepad - LeftThumbstickDeadzoneY", Value::Single(self.left_thumbstick_deadzone_y));
        settings.add("Gamepad - RightThumbstickDeadzoneX", Value::Single(self.right_thumbstick_deadzone_x));
        settings.add("Gamepad - RightThumbstickDeadzoneY", Value::Single(self.right_thumbstick_deadzone_y));
        settings.add("Gamepad - LeftThumbstickInvertX", Value::Bool(self.left_thumbstick_invert_x));
        settings.add("Gamepad - LeftThumbstickInvertY", Value::Bool(self.left_thumbstick_invert_y));
        settings.add("Gamepad - RightThumbstickInvertX", Value::Bool(self.right_thumbstick_invert_x));
        settings.add("Gamepad - RightThumbstickInvertY", Value::Bool(self.right_thumbstick_invert_y));
        settings.add("Gamepad - TriggersDeadzone", Value::Single(self.triggers_deadzone));
        settings.add("Gamepad - InterfaceDeadzoneX", Value::Single(self.interface_deadzone_x));
        settings.add("Gamepad - PanControl", Value::Int(self.pan_control_gamepad.0));
        settings.add("Mouse And Keyboard - PanControl", Value::Int(self.pan_control_keyboard.0));
        settings.add("Gamepad - InventoryMoveCD", Value::Int(self.inventory_move_cd as i64));
        dict.add("Settings", Value::Object(settings));
        dict.add("Mouse And Keyboard", bindings_to_value(&self.mode(InputMode::Keyboard).write_preferences()));
        dict.add("Gamepad", bindings_to_value(&self.mode(InputMode::XBoxGamepad).write_preferences()));
        dict.add("Mouse And Keyboard UI", bindings_to_value(&self.mode(InputMode::KeyboardUI).write_preferences()));
        dict.add("Gamepad UI", bindings_to_value(&self.mode(InputMode::XBoxGamepadUI).write_preferences()));
        dict
    }

    /// `ConditionalAddProfile`: for `mode`, removes from `dict` every binding list that vanilla's own default for this
    /// profile also has, then adds `dict` to `dicttouse` under `k` when anything is left.
    ///
    /// The comparison is kept as vanilla writes it: a list is removed when the original has a list of the same length
    /// under that name. When the lengths differ, the element loop runs, and it can only fail (C# reads
    /// `item.Value[i]` past the end when the saved list is longer and its prefix matches). That failure is an `Err`.
    pub fn conditional_add_profile(
        &self,
        dicttouse: &mut OrderedMap<Value>,
        k: &str,
        nm: InputMode,
        dict: &mut OrderedMap<Vec<String>>,
        originals: &OrderedMap<PlayerInputProfile>,
    ) -> Result<(), ProfileError> {
        if let Some(original) = originals.get(&self.name) {
            for (key, original_list) in original.mode(nm).write_preferences().iter() {
                let flag = match dict.get(key) {
                    None => false,
                    Some(value) => {
                        let mut flag = value.len() == original_list.len();
                        if !flag {
                            for (i, item) in value.iter().enumerate() {
                                let other = original_list
                                    .get(i)
                                    .ok_or_else(|| err(key, "index past the end of the default list"))?;
                                if item != other {
                                    flag = false;
                                    break;
                                }
                            }
                        }
                        flag
                    }
                };
                if flag {
                    dict.remove(key);
                }
            }
        }
        if !dict.is_empty() {
            dicttouse.add(k, bindings_to_value(dict));
        }
        Ok(())
    }

    /// `ConditionalAdd(dicttouse, a, b, check)`: adds `a` = `b` unless this profile has an original and `check` holds
    /// for it.
    pub fn conditional_add(
        &self,
        dicttouse: &mut OrderedMap<Value>,
        a: &str,
        b: Value,
        check: impl Fn(&PlayerInputProfile) -> bool,
        originals: &OrderedMap<PlayerInputProfile>,
    ) {
        let skip = match originals.get(&self.name) {
            Some(original) => check(original),
            None => false,
        };
        if !skip {
            dicttouse.add(a, b);
        }
    }

    /// `CopyGameplaySettingsFrom`: the gameplay keys of `mode` from `profile`.
    pub fn copy_gameplay_settings_from(&mut self, profile: &PlayerInputProfile, mode: InputMode) {
        const KEYS: [&str; 27] = [
            "MouseLeft", "MouseRight", "Up", "Down", "Left", "Right", "Jump", "Grapple", "SmartSelect", "SmartCursor",
            "QuickMount", "QuickHeal", "QuickMana", "QuickBuff", "Throw", "Inventory", "ViewZoomIn", "ViewZoomOut", "Loadout1",
            "Loadout2", "Loadout3", "NextLoadout", "PreviousLoadout", "ToggleCreativeMenu", "ToggleCameraMode", "ArmorSetAbility",
            "Dash",
        ];
        self.copy_keys_from(profile, mode, &KEYS);
    }

    /// `CopyHotbarSettingsFrom`.
    pub fn copy_hotbar_settings_from(&mut self, profile: &PlayerInputProfile, mode: InputMode) {
        const KEYS: [&str; 12] = [
            "HotbarMinus", "HotbarPlus", "Hotbar1", "Hotbar2", "Hotbar3", "Hotbar4", "Hotbar5", "Hotbar6", "Hotbar7", "Hotbar8",
            "Hotbar9", "Hotbar10",
        ];
        self.copy_keys_from(profile, mode, &KEYS);
    }

    /// `CopyMapSettingsFrom`.
    pub fn copy_map_settings_from(&mut self, profile: &PlayerInputProfile, mode: InputMode) {
        const KEYS: [&str; 6] = ["MapZoomIn", "MapZoomOut", "MapAlphaUp", "MapAlphaDown", "MapFull", "MapStyle"];
        self.copy_keys_from(profile, mode, &KEYS);
    }

    /// `CopyGamepadSettingsFrom`. The `mode` argument is not used by vanilla: both gamepad modes are always copied.
    pub fn copy_gamepad_settings_from(&mut self, profile: &PlayerInputProfile, _mode: InputMode) {
        const KEYS: [&str; 10] = [
            "RadialHotbar", "RadialQuickbar", "DpadSnap1", "DpadSnap2", "DpadSnap3", "DpadSnap4", "DpadRadial1", "DpadRadial2",
            "DpadRadial3", "DpadRadial4",
        ];
        self.copy_keys_from(profile, InputMode::XBoxGamepad, &KEYS);
        self.copy_keys_from(profile, InputMode::XBoxGamepadUI, &KEYS);
    }

    /// `CopyGamepadAdvancedSettingsFrom`: the deadzones, the invert flags, the inventory delay and both pan controls.
    pub fn copy_gamepad_advanced_settings_from(&mut self, profile: &PlayerInputProfile, _mode: InputMode) {
        self.triggers_deadzone = profile.triggers_deadzone;
        self.interface_deadzone_x = profile.interface_deadzone_x;
        self.left_thumbstick_deadzone_x = profile.left_thumbstick_deadzone_x;
        self.left_thumbstick_deadzone_y = profile.left_thumbstick_deadzone_y;
        self.right_thumbstick_deadzone_x = profile.right_thumbstick_deadzone_x;
        self.right_thumbstick_deadzone_y = profile.right_thumbstick_deadzone_y;
        self.left_thumbstick_invert_x = profile.left_thumbstick_invert_x;
        self.left_thumbstick_invert_y = profile.left_thumbstick_invert_y;
        self.right_thumbstick_invert_x = profile.right_thumbstick_invert_x;
        self.right_thumbstick_invert_y = profile.right_thumbstick_invert_y;
        self.inventory_move_cd = profile.inventory_move_cd;
        self.pan_control_keyboard = profile.pan_control_keyboard;
        self.pan_control_gamepad = profile.pan_control_gamepad;
    }

    /// `CopyKeysFrom`: for each key that `profile` has in `mode`, this profile's list for that key becomes a copy of it.
    /// A key that this profile does not have panics (the C# indexer throws).
    fn copy_keys_from(&mut self, profile: &PlayerInputProfile, mode: InputMode, keys: &[&str]) {
        for key in keys {
            if let Some(value) = profile.mode(mode).key_status.get(key) {
                let value = value.clone();
                let target = self
                    .mode_mut(mode)
                    .key_status
                    .get_mut(key)
                    .unwrap_or_else(|| panic!("KeyNotFoundException: {key}"));
                target.clear();
                target.extend(value);
            }
        }
    }

    /// `UsingDpadHotbar`: the four gamepad D-pad buttons are the radial hotbar's buttons in both gamepad modes (the UI mode
    /// checks its first three, then the fourth).
    pub fn using_dpad_hotbar(&self) -> bool {
        let gp = self.mode(InputMode::XBoxGamepad);
        let ui = self.mode(InputMode::XBoxGamepadUI);
        if gp.key_status["DpadRadial1"].contains(&"DPadUp".to_string())
            && gp.key_status["DpadRadial2"].contains(&"DPadRight".to_string())
            && gp.key_status["DpadRadial3"].contains(&"DPadDown".to_string())
            && gp.key_status["DpadRadial4"].contains(&"DPadLeft".to_string())
            && ui.key_status["DpadRadial1"].contains(&"DPadUp".to_string())
            && ui.key_status["DpadRadial2"].contains(&"DPadRight".to_string())
            && ui.key_status["DpadRadial3"].contains(&"DPadDown".to_string())
        {
            return ui.key_status["DpadRadial4"].contains(&"DPadLeft".to_string());
        }
        false
    }

    /// `UsingDpadMovekeys`: the same check for the move keys (`DpadSnap1..4`).
    pub fn using_dpad_movekeys(&self) -> bool {
        let gp = self.mode(InputMode::XBoxGamepad);
        let ui = self.mode(InputMode::XBoxGamepadUI);
        if gp.key_status["DpadSnap1"].contains(&"DPadUp".to_string())
            && gp.key_status["DpadSnap2"].contains(&"DPadRight".to_string())
            && gp.key_status["DpadSnap3"].contains(&"DPadDown".to_string())
            && gp.key_status["DpadSnap4"].contains(&"DPadLeft".to_string())
            && ui.key_status["DpadSnap1"].contains(&"DPadUp".to_string())
            && ui.key_status["DpadSnap2"].contains(&"DPadRight".to_string())
            && ui.key_status["DpadSnap3"].contains(&"DPadDown".to_string())
        {
            return ui.key_status["DpadSnap4"].contains(&"DPadLeft".to_string());
        }
        false
    }
}

/// `PlayerInput.OriginalProfiles["Redigit's Pick"].InputModes[mode].KeyStatus[key]`, as a copy.
fn original_bindings(
    originals: &OrderedMap<PlayerInputProfile>,
    mode: InputMode,
    key: &str,
) -> Result<Vec<String>, ProfileError> {
    let source = originals.get(MIGRATION_SOURCE).ok_or_else(|| err(key, "no original profile for the migration"))?;
    source
        .mode(mode)
        .key_status
        .get(key)
        .cloned()
        .ok_or_else(|| err(key, "no such trigger in the original profile"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::{read_json, write_object};
    use std::path::PathBuf;

    /// The profile of the synthetic fixture file, written by vanilla's layout at the top level.
    const PROFILE: &str = include_str!("../fixtures/input_profile_synthetic.json");

    fn no_preset(_: &mut KeyConfiguration, _: PresetProfiles, _: InputMode) {}

    /// A profile with its key tables set up (no presets), as `Initialize` leaves it before a file is read.
    fn set_up(name: &str) -> PlayerInputProfile {
        let mut p = PlayerInputProfile::new(name);
        p.initialize(PresetProfiles::None, &mut no_preset);
        p
    }

    fn bind(p: &mut PlayerInputProfile, mode: InputMode, key: &str, names: &[&str]) {
        p.mode_mut(mode).key_status.set(key, names.iter().map(|s| s.to_string()).collect());
    }

    fn list(p: &PlayerInputProfile, mode: InputMode, key: &str) -> Vec<String> {
        p.mode(mode).key_status[key].clone()
    }

    fn profile_object() -> OrderedMap<Value> {
        match read_json(PROFILE).expect("fixture parses") {
            Value::Object(map) => map,
            _ => panic!("the profile is an object"),
        }
    }

    #[test]
    fn fixture_profile_load_then_save_equals_the_input_bytes() {
        let mut p = set_up("Preset Charlie");
        p.load(&profile_object(), &OrderedMap::new()).expect("loads");
        assert_eq!(p.name, "Preset Charlie");
        assert_eq!(p.hotbar_radial_hold_time_required, 20);
        assert_eq!(p.pan_control_gamepad, ButtonControlMode(1));
        assert_eq!(p.left_thumbstick_deadzone_x, 0.2f32);
        assert_eq!(write_object(&p.save()), PROFILE);
    }

    #[test]
    fn every_bound_key_of_the_fixture_is_kept_in_order() {
        let mut p = set_up("Preset Charlie");
        p.load(&profile_object(), &OrderedMap::new()).unwrap();
        let file = profile_object();
        for (mode_key, mode) in [
            ("Mouse And Keyboard", InputMode::Keyboard),
            ("Gamepad", InputMode::XBoxGamepad),
            ("Mouse And Keyboard UI", InputMode::KeyboardUI),
            ("Gamepad UI", InputMode::XBoxGamepadUI),
        ] {
            let Value::Object(entries) = &file[mode_key] else { panic!() };
            let kept = p.mode(mode).write_preferences();
            assert_eq!(kept.keys(), entries.keys(), "{mode_key}: names and order");
        }
    }

    #[test]
    fn initialize_visits_the_four_modes_in_order_and_sets_up_every_trigger() {
        let mut p = PlayerInputProfile::new("x");
        let mut seen = Vec::new();
        p.initialize(PresetProfiles::Redigit, &mut |kc, style, mode| {
            assert_eq!(kc.key_status.len(), 60);
            assert_eq!(style, PresetProfiles::Redigit);
            seen.push(mode);
        });
        assert_eq!(
            seen,
            vec![InputMode::Keyboard, InputMode::KeyboardUI, InputMode::XBoxGamepad, InputMode::XBoxGamepadUI]
        );
    }

    #[test]
    fn defaults_match_the_field_initialisers() {
        let p = PlayerInputProfile::new("n");
        assert!(p.allow_editing);
        assert_eq!(p.hotbar_radial_hold_time_required, 16);
        assert!(p.hotbar_allows_radial());
        assert_eq!(p.inventory_move_cd, 6);
        assert_eq!(p.triggers_deadzone, 0.3f32);
        assert_eq!(p.pan_control_keyboard, ButtonControlMode::HOLD);
        assert_eq!(p.pan_control_gamepad, ButtonControlMode::ON_ALWAYS);
        assert_eq!(p.show_name(), "n");
    }

    #[test]
    fn hotbar_radial_off_means_minus_one() {
        let mut p = PlayerInputProfile::new("n");
        p.hotbar_radial_hold_time_required = -1;
        assert!(!p.hotbar_allows_radial());
    }

    #[test]
    fn settings_read_errors_name_the_entry_and_keep_earlier_entries() {
        let mut p = set_up("n");
        let mut dict = profile_object();
        // Load reads the settings in its own fixed order: Edittable first, then the hotbar time.
        let mut settings = OrderedMap::new();
        settings.add("Edittable", Value::Bool(false));
        settings.add("Gamepad - HotbarRadialHoldTime", Value::Float(16.0));
        settings.add("Gamepad - TriggersDeadzone", Value::Float(0.5));
        dict.set("Settings", Value::Object(settings));
        let e = p.load(&dict, &OrderedMap::new()).unwrap_err();
        assert_eq!(e.key, "Gamepad - HotbarRadialHoldTime");
        assert!(!p.allow_editing, "the entry before the error is applied");
        assert_eq!(p.triggers_deadzone, 0.3f32, "the entries after the error are not read");
    }

    #[test]
    fn migrations_copy_from_the_original_for_old_files() {
        let mut orig = set_up(MIGRATION_SOURCE);
        bind(&mut orig, InputMode::Keyboard, "ViewZoomIn", &["OemPlus"]);
        bind(&mut orig, InputMode::Keyboard, "ViewZoomOut", &["OemMinus"]);
        bind(&mut orig, InputMode::Keyboard, "ToggleCreativeMenu", &["F"]);
        bind(&mut orig, InputMode::Keyboard, "Loadout1", &["D1"]);
        bind(&mut orig, InputMode::Keyboard, "Loadout2", &["D2"]);
        bind(&mut orig, InputMode::Keyboard, "Loadout3", &["D3"]);
        bind(&mut orig, InputMode::Keyboard, "ToggleCameraMode", &["C"]);
        let mut originals = OrderedMap::new();
        originals.add(MIGRATION_SOURCE, orig);

        let mut dict: OrderedMap<Value> = OrderedMap::new();
        dict.add("Last Launched Version", Value::Int(100));
        let mut p = set_up("n");
        p.load(&dict, &originals).unwrap();
        assert_eq!(list(&p, InputMode::Keyboard, "ViewZoomIn"), vec!["OemPlus"]);
        assert_eq!(list(&p, InputMode::Keyboard, "ToggleCreativeMenu"), vec!["F"]);
        assert_eq!(list(&p, InputMode::Keyboard, "Loadout3"), vec!["D3"]);
        assert_eq!(list(&p, InputMode::KeyboardUI, "MouseLeft"), vec!["Mouse1"], "version < 227 adds Mouse1");

        // A file at version 326 runs no migration, so the Keyboard entries stay as set up (empty).
        dict.set("Last Launched Version", Value::Int(326));
        let mut q = set_up("n");
        q.load(&dict, &originals).unwrap();
        assert!(list(&q, InputMode::Keyboard, "ViewZoomIn").is_empty());
        assert!(list(&q, InputMode::KeyboardUI, "MouseLeft").is_empty());

        // Without the original, an old file is an error (vanilla throws a KeyNotFoundException).
        dict.set("Last Launched Version", Value::Int(100));
        let e = set_up("n").load(&dict, &OrderedMap::new()).unwrap_err();
        assert!(e.reason.contains("original"));
    }

    #[test]
    fn conditional_add_profile_removes_bindings_the_original_also_has() {
        let mut orig = set_up("Preset Charlie");
        bind(&mut orig, InputMode::Keyboard, "Up", &["W"]);
        bind(&mut orig, InputMode::Keyboard, "Down", &["S", "Down"]);
        let mut originals = OrderedMap::new();
        originals.add("Preset Charlie", orig);
        let p = set_up("Preset Charlie");

        let mut dict: OrderedMap<Vec<String>> = OrderedMap::new();
        dict.add("Up", vec!["W".into()]);
        dict.add("Down", vec!["S".into()]);
        dict.add("Jump", vec!["Space".into()]);
        let mut out: OrderedMap<Value> = OrderedMap::new();
        p.conditional_add_profile(&mut out, "Mouse And Keyboard", InputMode::Keyboard, &mut dict, &originals).unwrap();
        // Up: same length as the original's list, removed. Down: the lengths differ and the first name matches, so kept.
        assert_eq!(dict.keys(), vec!["Down", "Jump"]);
        assert_eq!(out.keys(), vec!["Mouse And Keyboard"]);
        assert_eq!(write_json_for_test(&out["Mouse And Keyboard"]), "{\n  \"Down\": [\n    \"S\"\n  ],\n  \"Jump\": [\n    \"Space\"\n  ]\n}");
    }

    #[test]
    fn conditional_add_profile_drops_a_same_length_list_whatever_its_names() {
        // Vanilla's comparison: when the counts match, the element loop never runs, so the list is removed.
        let mut orig = set_up("Preset Charlie");
        bind(&mut orig, InputMode::Keyboard, "Down", &["S", "Down"]);
        let mut originals = OrderedMap::new();
        originals.add("Preset Charlie", orig);
        let p = set_up("Preset Charlie");
        let mut dict: OrderedMap<Vec<String>> = OrderedMap::new();
        dict.add("Down", vec!["X".into(), "Y".into()]);
        let mut out: OrderedMap<Value> = OrderedMap::new();
        p.conditional_add_profile(&mut out, "k", InputMode::Keyboard, &mut dict, &originals).unwrap();
        assert!(dict.is_empty());
        assert!(out.is_empty(), "an empty dict is not added");
    }

    #[test]
    fn conditional_add_profile_fails_when_a_longer_list_matches_the_original_prefix() {
        let mut orig = set_up("Preset Charlie");
        bind(&mut orig, InputMode::Keyboard, "Up", &["W"]);
        let mut originals = OrderedMap::new();
        originals.add("Preset Charlie", orig);
        let p = set_up("Preset Charlie");
        let mut dict: OrderedMap<Vec<String>> = OrderedMap::new();
        dict.add("Up", vec!["W".into(), "Q".into()]);
        let mut out: OrderedMap<Value> = OrderedMap::new();
        let e = p.conditional_add_profile(&mut out, "k", InputMode::Keyboard, &mut dict, &originals).unwrap_err();
        assert_eq!(e.key, "Up");
    }

    #[test]
    fn conditional_add_adds_unless_the_original_passes_the_check() {
        let mut originals = OrderedMap::new();
        originals.add("Preset Charlie", set_up("Preset Charlie"));
        let p = set_up("Preset Charlie");
        let mut out: OrderedMap<Value> = OrderedMap::new();
        p.conditional_add(&mut out, "Edittable", Value::Bool(true), |o| o.allow_editing, &originals);
        assert!(out.is_empty(), "the original has the same value, so nothing is added");
        p.conditional_add(&mut out, "Edittable", Value::Bool(true), |o| !o.allow_editing, &originals);
        assert_eq!(out["Edittable"], Value::Bool(true));
        let mut none: OrderedMap<Value> = OrderedMap::new();
        p.conditional_add(&mut none, "x", Value::Int(1), |_| true, &OrderedMap::new());
        assert_eq!(none["x"], Value::Int(1), "no original means the entry is added");
    }

    #[test]
    fn copy_helpers_copy_their_keys_and_only_those() {
        let mut src = set_up("src");
        bind(&mut src, InputMode::Keyboard, "Throw", &["Q"]);
        bind(&mut src, InputMode::Keyboard, "Hotbar1", &["D1"]);
        bind(&mut src, InputMode::Keyboard, "MapFull", &["M"]);
        bind(&mut src, InputMode::XBoxGamepad, "DpadSnap1", &["DPadLeft"]);
        bind(&mut src, InputMode::XBoxGamepadUI, "DpadRadial1", &["DPadUp"]);
        let mut dst = set_up("dst");
        bind(&mut dst, InputMode::Keyboard, "Jump", &["Space"]);

        dst.copy_gameplay_settings_from(&src, InputMode::Keyboard);
        assert_eq!(list(&dst, InputMode::Keyboard, "Throw"), vec!["Q"]);
        assert_eq!(list(&dst, InputMode::Keyboard, "Jump"), Vec::<String>::new(), "Jump was copied from an empty list");
        assert!(list(&dst, InputMode::Keyboard, "Hotbar1").is_empty(), "hotbar keys are not gameplay keys");

        dst.copy_hotbar_settings_from(&src, InputMode::Keyboard);
        assert_eq!(list(&dst, InputMode::Keyboard, "Hotbar1"), vec!["D1"]);

        dst.copy_map_settings_from(&src, InputMode::Keyboard);
        assert_eq!(list(&dst, InputMode::Keyboard, "MapFull"), vec!["M"]);

        dst.copy_gamepad_settings_from(&src, InputMode::Keyboard);
        assert_eq!(list(&dst, InputMode::XBoxGamepad, "DpadSnap1"), vec!["DPadLeft"]);
        assert_eq!(list(&dst, InputMode::XBoxGamepadUI, "DpadRadial1"), vec!["DPadUp"], "both gamepad modes are copied");
    }

    #[test]
    fn copy_gamepad_advanced_copies_the_stick_and_trigger_settings() {
        let mut src = PlayerInputProfile::new("src");
        src.triggers_deadzone = 0.5;
        src.right_thumbstick_invert_y = true;
        src.inventory_move_cd = 9;
        src.pan_control_keyboard = ButtonControlMode::CLICK;
        let mut dst = PlayerInputProfile::new("dst");
        dst.copy_gamepad_advanced_settings_from(&src, InputMode::XBoxGamepad);
        assert_eq!(dst.triggers_deadzone, 0.5);
        assert!(dst.right_thumbstick_invert_y);
        assert_eq!(dst.inventory_move_cd, 9);
        assert_eq!(dst.pan_control_keyboard, ButtonControlMode::CLICK);
        assert_eq!(dst.pan_control_gamepad, ButtonControlMode::ON_ALWAYS);
    }

    #[test]
    fn copy_keys_from_panics_when_the_target_lacks_the_key() {
        let mut src = set_up("src");
        bind(&mut src, InputMode::Keyboard, "Throw", &["Q"]);
        let mut dst = PlayerInputProfile::new("dst");
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dst.copy_gameplay_settings_from(&src, InputMode::Keyboard)));
        assert!(r.is_err(), "the target has no key table yet: the C# indexer throws");
    }

    fn dpad(p: &mut PlayerInputProfile, mode: InputMode, key: &str, button: &str) {
        bind(p, mode, key, &[button]);
    }

    #[test]
    fn dpad_hotbar_and_movekeys_need_all_the_buttons_in_both_gamepad_modes() {
        let mut p = set_up("n");
        assert!(!p.using_dpad_hotbar());
        assert!(!p.using_dpad_movekeys());
        for (i, button) in ["DPadUp", "DPadRight", "DPadDown", "DPadLeft"].into_iter().enumerate() {
            let n = i + 1;
            dpad(&mut p, InputMode::XBoxGamepad, &format!("DpadRadial{n}"), button);
            dpad(&mut p, InputMode::XBoxGamepad, &format!("DpadSnap{n}"), button);
            if n <= 3 {
                dpad(&mut p, InputMode::XBoxGamepadUI, &format!("DpadRadial{n}"), button);
                dpad(&mut p, InputMode::XBoxGamepadUI, &format!("DpadSnap{n}"), button);
            }
        }
        assert!(!p.using_dpad_hotbar(), "the UI's fourth radial button is still empty");
        assert!(!p.using_dpad_movekeys(), "the UI's fourth move button is still empty");
        dpad(&mut p, InputMode::XBoxGamepadUI, "DpadRadial4", "DPadLeft");
        dpad(&mut p, InputMode::XBoxGamepadUI, "DpadSnap4", "DPadLeft");
        assert!(p.using_dpad_hotbar());
        assert!(p.using_dpad_movekeys());
        dpad(&mut p, InputMode::XBoxGamepad, "DpadRadial2", "A");
        assert!(!p.using_dpad_hotbar(), "one wrong button in the gamepad mode is enough to fail");
        assert!(p.using_dpad_movekeys());
    }

    #[test]
    fn the_dpad_button_names_are_the_xna_names() {
        for name in ["DPadUp", "DPadRight", "DPadDown", "DPadLeft"] {
            assert!(crate::xna::button_from_name(name).is_some(), "{name}");
        }
    }

    /// The real file, copied: every profile loads and saves to the same text. Skipped when the file is absent.
    #[test]
    fn real_profiles_load_then_save_to_the_same_text() {
        let Some(home) = std::env::var_os("HOME") else { return };
        let real = PathBuf::from(home).join(".local/share/Terraria/input profiles.json");
        if !real.is_file() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("trs_input_profile_real_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let copy = dir.join("input profiles.json");
        std::fs::copy(&real, &copy).unwrap();
        let text = std::fs::read_to_string(&copy).unwrap();
        let Value::Object(top) = read_json(&text).unwrap() else { panic!() };
        let mut checked = 0;
        for (name, value) in top.iter() {
            let Value::Object(obj) = value else { continue };
            let mut p = set_up(name);
            p.load(obj, &OrderedMap::new()).unwrap();
            assert_eq!(write_object(&p.save()), write_object(obj), "profile {name}");
            checked += 1;
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(checked >= 1);
    }

    fn write_json_for_test(v: &Value) -> String {
        crate::preferences::write_json(v)
    }
}
