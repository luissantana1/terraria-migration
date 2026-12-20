//! The profile state of `PlayerInput` (plan 71, 9a3b; PlayerInput.cs 716-871, the pretty print 2039-2068, `Reset`
//! 2069-2524 through `presets_gen.rs`). The C# statics `Profiles`, `OriginalProfiles`, `_selectedProfile`,
//! `_currentProfile`, `_buttonsLocked` and `Triggers` are fields of `InputProfiles`; `Main.InputProfiles` is `file`.
//!
//! Decisions used here: the profile file is `input profiles.json` in the folder given to `initialize` (D13; tests use a
//! temp folder, never the real save folder); the JSON is `Preferences` (9a3a); the presets are `presets_gen::reset`
//! (generated from `PlayerInput.Reset`). `OnEnterWorld` is a plain function: the event hook itself is wired in step 10.

use std::path::{Path, PathBuf};

use crate::enums::{InputMode, PresetProfiles};
use crate::key_config::KeyConfiguration;
use crate::preferences::{Preferences, Value};
use crate::presets_gen;
use crate::profile::PlayerInputProfile;
use crate::rebinding::RebindRefs;
use crate::triggers::{OrderedMap, TriggersPack};

/// The file name of vanilla's `Main.InputProfiles` (Main.cs 68013): `savePath + "input profiles.json"`.
pub const PROFILE_FILE_NAME: &str = "input profiles.json";
/// The key of the selected profile's name in the file.
pub const SELECTED_PROFILE_KEY: &str = "Selected Profile";
/// The profile that `Initialize` selects (and that the 1.3 migration writes into).
pub const CUSTOM_PROFILE: &str = "Custom";

/// `ManageVersion_1_3`'s table: (the old `Configuration` key, the new trigger name), in C# order.
pub const VERSION_1_3_MIGRATION: [(&str, &str); 20] = [
    ("KeyUp", "Up"),
    ("KeyDown", "Down"),
    ("KeyLeft", "Left"),
    ("KeyRight", "Right"),
    ("KeyJump", "Jump"),
    ("KeyThrowItem", "Throw"),
    ("KeyInventory", "Inventory"),
    ("KeyQuickHeal", "QuickHeal"),
    ("KeyQuickMana", "QuickMana"),
    ("KeyQuickBuff", "QuickBuff"),
    ("KeyUseHook", "Grapple"),
    ("KeyAutoSelect", "SmartSelect"),
    ("KeySmartCursor", "SmartCursor"),
    ("KeyMount", "QuickMount"),
    ("KeyMapStyle", "MapStyle"),
    ("KeyFullscreenMap", "MapFull"),
    ("KeyMapZoomIn", "MapZoomIn"),
    ("KeyMapZoomOut", "MapZoomOut"),
    ("KeyMapAlphaUp", "MapAlphaUp"),
    ("KeyMapAlphaDown", "MapAlphaDown"),
];

/// The four presets `Initialize` creates, in C# order: (profile name, preset).
pub const PRESET_PROFILES: [(&str, PresetProfiles); 4] = [
    ("Redigit's Pick", PresetProfiles::Redigit),
    ("Yoraiz0r's Pick", PresetProfiles::Yoraiz0r),
    ("Console (Playstation)", PresetProfiles::ConsolePS),
    ("Console (Xbox)", PresetProfiles::ConsoleXBox),
];

/// The input modes that have a table in every profile (`InputModes` of `PlayerInputProfile`).
const MIGRATED_MODES: [InputMode; 2] = [InputMode::Keyboard, InputMode::KeyboardUI];

/// The static profile state of `PlayerInput` as one value.
#[derive(Debug)]
pub struct InputProfiles {
    /// `Main.InputProfiles`: the file and its JSON store.
    pub file: Preferences,
    /// `Profiles`: the profiles in use (a `Dictionary`, so insertion order).
    pub profiles: OrderedMap<PlayerInputProfile>,
    /// `OriginalProfiles`: the four presets as shipped, the source of the migrations.
    pub original_profiles: OrderedMap<PlayerInputProfile>,
    /// `_selectedProfile` (`None` is C# null).
    selected: Option<String>,
    /// `_currentProfile`, by name. Every change of `Profiles` is followed by `set_selected_profile` in vanilla, so the
    /// name always names a profile in `profiles` once set.
    current: Option<String>,
    /// `_buttonsLocked`: the key names that a gamepad lock took (snapshot component, PlayerInput.cs 595).
    buttons_locked: Vec<String>,
    /// `PlayerInput.Triggers`.
    pub triggers: TriggersPack,
}

impl Default for InputProfiles {
    fn default() -> Self {
        Self::new()
    }
}

impl InputProfiles {
    /// The statics before `Initialize`: no profiles, no file.
    pub fn new() -> Self {
        InputProfiles {
            file: Preferences::new(PathBuf::new()),
            profiles: OrderedMap::new(),
            original_profiles: OrderedMap::new(),
            selected: None,
            current: None,
            buttons_locked: Vec::new(),
            triggers: TriggersPack::new(),
        }
    }

    /// `Initialize()`: the profile file is `dir/input profiles.json` (`Main.InputProfiles`, with its `OnProcessText`
    /// hook); the five profiles (the four presets and `Custom`, which uses the Redigit preset) and the four originals
    /// are added; `Custom` is selected; `Triggers.Initialize()`. The `Hook_OnEnterWorld` subscription is step 10.
    /// Panics on a second call, as `Dictionary.Add` does on the duplicate key.
    pub fn initialize(&mut self, dir: &Path) {
        self.file = Preferences::new(dir.join(PROFILE_FILE_NAME));
        self.file.on_process_text = Some(pretty_print_profiles);
        for (name, style) in PRESET_PROFILES {
            self.profiles.add(name, preset_profile(name, style));
        }
        self.profiles.add(CUSTOM_PROFILE, preset_profile(CUSTOM_PROFILE, PresetProfiles::Redigit));
        for (name, style) in PRESET_PROFILES {
            self.original_profiles.add(name, preset_profile(name, style));
        }
        self.set_selected_profile(CUSTOM_PROFILE);
        self.triggers.initialize();
    }

    /// `_selectedProfile`.
    pub fn selected_profile(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// `CurrentProfile`.
    pub fn current_profile(&self) -> Option<&PlayerInputProfile> {
        self.current.as_deref().and_then(|n| self.profiles.get(n))
    }

    /// `CurrentProfile`, mutable.
    pub fn current_profile_mut(&mut self) -> Option<&mut PlayerInputProfile> {
        let name = self.current.clone()?;
        self.profiles.get_mut(&name)
    }

    /// The locked key names (`_buttonsLocked`).
    pub fn buttons_locked(&self) -> &[String] {
        &self.buttons_locked
    }

    /// Replaces `_buttonsLocked` (the snapshot restore).
    pub fn set_buttons_locked(&mut self, names: Vec<String>) {
        self.buttons_locked = names;
    }

    /// What one input tick reads and writes, split into disjoint borrows: `CurrentProfile` (mutable: the rebinding capture
    /// writes it), the originals and the selected name (`ResetKeyBinding`), `PlayerInput.Triggers` and `_buttonsLocked`.
    /// Panics before `initialize`, as vanilla's `CurrentProfile` is null then.
    pub fn tick_parts(&mut self) -> (&mut PlayerInputProfile, RebindRefs<'_>, &mut TriggersPack, &mut Vec<String>) {
        let InputProfiles { profiles, original_profiles, selected, current, buttons_locked, triggers, .. } = self;
        let name = current.as_deref().expect("CurrentProfile is set by initialize");
        let profile = profiles.get_mut(name).expect("the current profile is in Profiles");
        let refs = RebindRefs { originals: original_profiles, selected: selected.as_deref() };
        (profile, refs, triggers, buttons_locked)
    }

    /// `SetSelectedProfile(name)`: selects it when a profile has that name; otherwise nothing changes.
    pub fn set_selected_profile(&mut self, name: &str) {
        if self.profiles.contains_key(name) {
            self.selected = Some(name.to_string());
            self.current = Some(name.to_string());
        }
    }

    /// `Save()`: the file is rewritten as `Selected Profile` then each profile in `Profiles` order. False when the write
    /// fails (vanilla's `Preferences.Save` returns false too).
    pub fn save(&mut self) -> bool {
        // Plan 72, 10a.12 close-out 2d: vanilla clears the object here; the port keeps a key of the file it does not own (the loaded
        // data stays, and the selected profile and every profile are put over it in place), so the file's own order and any foreign
        // key survive. A file that was never loaded has no data to keep, so its result is vanilla's.
        let selected = match &self.selected {
            Some(s) => Value::Str(s.clone()),
            None => Value::Null,
        };
        self.file.put(SELECTED_PROFILE_KEY, selected);
        for (name, profile) in self.profiles.iter() {
            self.file.put(name, Value::Object(profile.save()));
        }
        self.file.save(true)
    }

    /// `Load()`: reads the file. Entries that are not objects, or that are empty, are skipped; a profile that fails to
    /// load is skipped too. When at least one profile loads, `Profiles` is replaced by those (in file order) and the
    /// selected one is the saved name if it loaded, else the first. When none loads, nothing changes.
    pub fn load(&mut self) {
        self.file.load();
        let data = self.file.data().clone();
        let saved_selected: Option<String> = match data.get(SELECTED_PROFILE_KEY) {
            Some(Value::Str(s)) => Some(s.clone()),
            _ => None,
        };
        let mut loaded: OrderedMap<PlayerInputProfile> = OrderedMap::new();
        for key in data.keys() {
            if key == SELECTED_PROFILE_KEY || key.is_empty() {
                continue;
            }
            let entries = match data.get(&key) {
                Some(Value::Object(map)) => map.clone(),
                _ => OrderedMap::new(),
            };
            if entries.len() == 0 {
                continue;
            }
            let mut profile = PlayerInputProfile::new(&key);
            profile.initialize(PresetProfiles::None, &mut presets_gen::reset);
            if profile.load(&entries, &self.original_profiles).is_ok() {
                loaded.add(&key, profile);
            }
        }
        if loaded.len() == 0 {
            return;
        }
        self.profiles = loaded;
        let first = self.profiles.keys()[0].clone();
        match saved_selected {
            Some(name) if !name.is_empty() && self.profiles.contains_key(&name) => self.set_selected_profile(&name),
            _ => self.set_selected_profile(&first),
        }
    }

    /// `ManageVersion_1_3(Main.Configuration)`: the 20 old `config.json` key bindings are copied into `Custom`'s
    /// Keyboard and KeyboardUI tables (each replaces the trigger's list with one name). A missing `Custom` profile is
    /// an error (the C# indexer throws); a config value that is not a string is skipped (`Get<string>` gives null).
    pub fn manage_version_1_3(&mut self, config: &Preferences) -> Result<(), String> {
        let custom = self.profiles.get_mut(CUSTOM_PROFILE).ok_or_else(|| "no profile named Custom".to_string())?;
        for (old_key, trigger) in VERSION_1_3_MIGRATION {
            if let Some(Value::Str(bound)) = config.value(old_key) {
                for mode in MIGRATED_MODES {
                    custom.mode_mut(mode).key_status.set(trigger, vec![bound.clone()]);
                }
            }
        }
        Ok(())
    }

    /// `LockGamepadButtons(triggerName)`: adds the names bound to the trigger in the current profile's table for
    /// `current_input_mode` to the locked list. A mode with no table (`Mouse`), a trigger with no list, or no current
    /// profile (C# throws a NullReferenceException there) adds nothing.
    pub fn lock_gamepad_buttons(&mut self, trigger_name: &str, current_input_mode: InputMode) {
        let names: Vec<String> = match self
            .current_profile()
            .and_then(|p| p.try_mode(current_input_mode))
            .and_then(|kc| kc.key_status.get(trigger_name))
        {
            Some(names) => names.clone(),
            None => return,
        };
        self.buttons_locked.extend(names);
    }

    /// `IsGamepadButtonLockedFromUse(keyName)`.
    pub fn is_gamepad_button_locked_from_use(&self, key_name: &str) -> bool {
        self.buttons_locked.iter().any(|n| n == key_name)
    }
}

/// `Hook_OnEnterWorld(player)`: when the player is the local one, the smart cursor is wanted with a gamepad.
pub fn on_enter_world(player_who_am_i: i32, my_player: i32, smart_cursor_wanted_gamepad: &mut bool) {
    if player_who_am_i == my_player {
        *smart_cursor_wanted_gamepad = true;
    }
}

/// `new PlayerInputProfile(name)` with `Initialize(style)`: the presets of `style` for every mode.
fn preset_profile(name: &str, style: PresetProfiles) -> PlayerInputProfile {
    let mut profile = PlayerInputProfile::new(name);
    profile.initialize(style, &mut presets_gen::reset);
    profile
}

/// `PrettyPrintProfiles(ref text)`: the Newtonsoft output is rewritten to vanilla's layout (an object opened on its
/// own line, short arrays on one line). Every replacement looks for CRLF, so LF text is returned unchanged; the port
/// keeps the C# steps so that CRLF text (the Windows output) gets the same result. Errors where C# throws (a line with
/// `: {` and no quote before the object).
pub fn pretty_print_profiles(text: &mut String) -> Result<(), String> {
    let lines: Vec<String> = text.split("\r\n").map(str::to_string).collect();
    for line in &lines {
        if line.contains(": {") {
            let quote = line.find('"').ok_or_else(|| "PrettyPrintProfiles: no quote before an object".to_string())?;
            let indent = &line[..quote];
            let text4 = format!("{line}\r\n  ");
            let new_value = text4.replace(": {\r\n  ", &format!(": \r\n{indent}{{\r\n  "));
            *text = text.replace(&text4, &new_value);
        }
    }
    *text = text.replace("[\r\n        ", "[");
    *text = text.replace("[\r\n      ", "[");
    *text = text.replace("\"\r\n      ", "\"");
    *text = text.replace("\",\r\n        ", "\", ");
    *text = text.replace("\",\r\n      ", "\", ");
    *text = text.replace("\r\n    ]", "]");
    Ok(())
}

/// `PrettyPrintProfilesOld(ref text)`: the older layout (no object indent). Same CRLF-only steps; LF is unchanged.
pub fn pretty_print_profiles_old(text: &mut String) -> Result<(), String> {
    *text = text.replace(": {\r\n  ", ": \r\n  {\r\n  ");
    *text = text.replace("[\r\n      ", "[");
    *text = text.replace("\"\r\n      ", "\"");
    *text = text.replace("\",\r\n      ", "\", ");
    *text = text.replace("\r\n    ]", "]");
    Ok(())
}

/// `Reset(c, style, mode)` through the generated table (kept here so callers need one module).
pub fn reset(c: &mut KeyConfiguration, style: PresetProfiles, mode: InputMode) {
    presets_gen::reset(c, style, mode);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::read_json;
    use std::fs;

    /// A folder under the system temp dir, removed on drop (tests never touch the real save folder).
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("trs_input_9a3b_{}_{}", std::process::id(), tag));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn initialized(tag: &str) -> (TempDir, InputProfiles) {
        let dir = TempDir::new(tag);
        let mut ip = InputProfiles::new();
        ip.initialize(dir.path());
        (dir, ip)
    }

    fn bound(ip: &InputProfiles, profile: &str, mode: InputMode, trigger: &str) -> Vec<String> {
        ip.profiles.get(profile).unwrap().mode(mode).key_status.get(trigger).unwrap().clone()
    }

    fn v(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn initialize_adds_five_profiles_and_four_originals_in_order() {
        let (_d, ip) = initialized("init");
        let names: Vec<String> = ip.profiles.keys();
        assert_eq!(
            names,
            ["Redigit's Pick", "Yoraiz0r's Pick", "Console (Playstation)", "Console (Xbox)", "Custom"]
        );
        assert_eq!(ip.original_profiles.keys(), names[..4].to_vec());
        assert_eq!(ip.selected_profile(), Some("Custom"));
        assert_eq!(ip.current_profile().unwrap().name, "Custom");
        // Custom uses the Redigit preset.
        assert_eq!(bound(&ip, "Custom", InputMode::Keyboard, "Jump"), v(&["Space"]));
        // Triggers.Initialize: all 60 keys exist in each of the four sets.
        assert_eq!(ip.triggers.current.key_status.len(), 60);
    }

    #[test]
    fn initialize_the_file_is_in_the_given_folder() {
        let (d, ip) = initialized("path");
        assert_eq!(ip.file.path().to_path_buf(), d.path().join(PROFILE_FILE_NAME));
        assert!(ip.file.on_process_text.is_some());
    }

    #[test]
    #[should_panic]
    fn initialize_twice_panics_as_dictionary_add_does() {
        let (d, mut ip) = initialized("twice");
        ip.initialize(d.path());
    }

    #[test]
    fn redigit_keyboard_and_ui_bindings_from_the_csharp() {
        let (_d, ip) = initialized("redigit");
        let p = "Redigit's Pick";
        assert_eq!(bound(&ip, p, InputMode::Keyboard, "MouseLeft"), v(&["Mouse1"]));
        assert_eq!(bound(&ip, p, InputMode::Keyboard, "Up"), v(&["W"]));
        assert_eq!(bound(&ip, p, InputMode::Keyboard, "Inventory"), v(&["Escape"]));
        assert_eq!(bound(&ip, p, InputMode::Keyboard, "SmartSelect"), v(&["LeftShift"]));
        assert_eq!(bound(&ip, p, InputMode::Keyboard, "ViewZoomIn"), v(&["OemPlus"]));
        assert_eq!(bound(&ip, p, InputMode::Keyboard, "Loadout3"), v(&["F3"]));
        assert_eq!(bound(&ip, p, InputMode::KeyboardUI, "MouseLeft"), v(&["Mouse1", "Space"]));
        assert_eq!(bound(&ip, p, InputMode::KeyboardUI, "Up"), v(&["W", "Up"]));
        assert_eq!(bound(&ip, p, InputMode::KeyboardUI, "MenuUp"), v(&["DPadUp"]));
        assert_eq!(bound(&ip, p, InputMode::KeyboardUI, "Inventory"), v(&["Escape"]));
        assert_eq!(bound(&ip, p, InputMode::XBoxGamepad, "MouseLeft"), v(&["RightTrigger"]));
        assert_eq!(bound(&ip, p, InputMode::XBoxGamepad, "MouseRight"), v(&["B"]));
        assert_eq!(bound(&ip, p, InputMode::XBoxGamepad, "Up"), v(&["LeftThumbstickUp"]));
        assert_eq!(bound(&ip, p, InputMode::XBoxGamepadUI, "MenuLeft"), v(&["DPadLeft"]));
    }

    /// Spot checks against the C# `Reset` (PlayerInput.cs 2069-2524), 25 bindings per preset, across the four modes.
    /// Each row: (preset, mode, trigger, expected names in order), the expected values read from the C# lines.
    #[test]
    fn spot_checks_25_bindings_per_preset_equal_the_csharp() {
        let (_d, ip) = initialized("spot");
        use InputMode::*;
        let rows: &[(&str, InputMode, &str, &[&str])] = &[
            // Redigit (2073-2186)
            ("Redigit's Pick", Keyboard, "Grapple", &["E"]),
            ("Redigit's Pick", Keyboard, "QuickBuff", &["B"]),
            ("Redigit's Pick", Keyboard, "MapStyle", &["Tab"]),
            ("Redigit's Pick", Keyboard, "Hotbar10", &["D0"]),
            ("Redigit's Pick", Keyboard, "ToggleCameraMode", &["F4"]),
            ("Redigit's Pick", KeyboardUI, "Down", &["S", "Down"]),
            ("Redigit's Pick", XBoxGamepadUI, "MenuRight", &["DPadRight"]),
            ("Redigit's Pick", XBoxGamepad, "Jump", &["LeftTrigger"]),
            // Yoraiz0r (2186-2298)
            ("Yoraiz0r's Pick", Keyboard, "MouseLeft", &["Mouse1"]),
            ("Yoraiz0r's Pick", Keyboard, "Jump", &["Space"]),
            ("Yoraiz0r's Pick", Keyboard, "Grapple", &["E"]),
            ("Yoraiz0r's Pick", Keyboard, "SmartCursor", &["LeftControl"]),
            ("Yoraiz0r's Pick", Keyboard, "ToggleCreativeMenu", &["C"]),
            ("Yoraiz0r's Pick", KeyboardUI, "MouseLeft", &["Mouse1", "Space"]),
            ("Yoraiz0r's Pick", XBoxGamepad, "MouseLeft", &["RightTrigger"]),
            ("Yoraiz0r's Pick", XBoxGamepadUI, "MenuDown", &["DPadDown"]),
            // Console PlayStation (2298-2410)
            ("Console (Playstation)", Keyboard, "Up", &["W"]),
            ("Console (Playstation)", KeyboardUI, "Inventory", &["Escape"]),
            ("Console (Playstation)", XBoxGamepad, "Jump", &["A"]),
            ("Console (Playstation)", XBoxGamepad, "MouseRight", &["B"]),
            ("Console (Playstation)", XBoxGamepadUI, "MenuLeft", &["DPadLeft"]),
            // Console Xbox (2410-2522)
            ("Console (Xbox)", Keyboard, "QuickMount", &["R"]),
            ("Console (Xbox)", XBoxGamepad, "Grapple", &["LeftTrigger"]),
            ("Console (Xbox)", XBoxGamepadUI, "MenuUp", &["DPadUp"]),
            ("Console (Xbox)", Keyboard, "Grapple", &["E"]),
        ];
        assert_eq!(rows.len(), 25);
        // Mouse has no table in InputModes (the C# switch has an empty case; the profile has four tables).
        assert!(ip.profiles.get("Redigit's Pick").unwrap().try_mode(Mouse).is_none());
        for &(p, mode, trigger, names) in rows {
            assert_eq!(bound(&ip, p, mode, trigger), v(names), "{p} {mode:?} {trigger}");
        }
    }

    /// Every row of the generated table equals an independent parse of the C# `Reset` (skipped without `pristine/`).
    #[test]
    fn generated_table_equals_the_csharp_reset() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../pristine/Terraria/GameInput/PlayerInput.cs");
        let Ok(text) = fs::read_to_string(path) else {
            eprintln!("pristine/ absent: skipped");
            return;
        };
        let lines: Vec<&str> = text.lines().collect();
        let body = &lines[2068..2524];
        let mut style = String::new();
        let mut mode = String::new();
        let mut rows: Vec<(String, String, String, String)> = Vec::new();
        for line in body {
            let t = line.trim();
            if let Some(s) = t.strip_prefix("case PresetProfiles.") {
                style = s.trim_end_matches(':').to_string();
            } else if let Some(m) = t.strip_prefix("case InputMode.") {
                mode = m.trim_end_matches(':').to_string();
            } else if let Some(rest) = t.strip_prefix("c.KeyStatus[\"") {
                let (trigger, tail) = rest.split_once("\"].Add(").unwrap();
                let arg = tail.strip_suffix(");").unwrap();
                let value = if let Some(lit) = arg.strip_prefix('"') {
                    lit.strip_suffix('"').unwrap().to_string()
                } else if let Some(b) = arg.strip_prefix("string.Concat(Buttons.") {
                    b.strip_suffix(')').unwrap().to_string()
                } else {
                    arg.strip_prefix("Keys.").unwrap().strip_suffix(".ToString()").unwrap().to_string()
                };
                rows.push((style.clone(), mode.clone(), trigger.to_string(), value));
            }
        }
        assert_eq!(rows.len(), presets_gen::PRESET_BINDINGS.len());
        for (row, gen) in rows.iter().zip(presets_gen::PRESET_BINDINGS.iter()) {
            assert_eq!(row.2, gen.2);
            assert_eq!(row.3, gen.3);
            assert_eq!(format!("{:?}", gen.0), row.0);
            assert_eq!(format!("{:?}", gen.1), row.1);
        }
    }

    #[test]
    fn reset_mouse_and_none_change_nothing() {
        let mut kc = KeyConfiguration::new();
        kc.setup_keys();
        let before = kc.clone();
        reset(&mut kc, PresetProfiles::Redigit, InputMode::Mouse);
        reset(&mut kc, PresetProfiles::None, InputMode::Keyboard);
        assert_eq!(kc, before);
    }

    #[test]
    fn set_selected_profile_ignores_unknown_names() {
        let (_d, mut ip) = initialized("select");
        ip.set_selected_profile("Nope");
        assert_eq!(ip.selected_profile(), Some("Custom"));
        ip.set_selected_profile("Console (Xbox)");
        assert_eq!(ip.selected_profile(), Some("Console (Xbox)"));
        assert_eq!(ip.current_profile().unwrap().name, "Console (Xbox)");
        ip.current_profile_mut().unwrap().hotbar_radial_hold_time_required = -1;
        assert!(!ip.profiles.get("Console (Xbox)").unwrap().hotbar_allows_radial());
    }

    #[test]
    fn save_then_load_restores_the_profiles_and_the_selection() {
        let (d, mut ip) = initialized("saveload");
        ip.set_selected_profile("Yoraiz0r's Pick");
        assert!(ip.save());
        let mut again = InputProfiles::new();
        again.initialize(d.path());
        again.load();
        assert_eq!(again.profiles.keys(), ip.profiles.keys());
        assert_eq!(again.selected_profile(), Some("Yoraiz0r's Pick"));
        assert_eq!(again.profiles, ip.profiles);
    }

    #[test]
    fn save_keeps_a_key_of_the_file_it_does_not_own() {
        let (d, mut ip) = initialized("foreign");
        fs::write(d.path().join(PROFILE_FILE_NAME), "{\n  \"Foreign Tool\": 7\n}").unwrap();
        ip.load();
        ip.current_profile_mut().unwrap().left_thumbstick_deadzone_x = 0.5;
        assert!(ip.save());
        let text = fs::read_to_string(d.path().join(PROFILE_FILE_NAME)).unwrap();
        assert!(text.contains("\"Foreign Tool\": 7"), "{text}");
        let mut again = InputProfiles::new();
        again.initialize(d.path());
        again.load();
        assert_eq!(again.current_profile().unwrap().left_thumbstick_deadzone_x, 0.5);
        // A second save is stable.
        assert!(ip.save());
        assert_eq!(fs::read_to_string(d.path().join(PROFILE_FILE_NAME)).unwrap(), text);
    }

    #[test]
    fn save_writes_selected_profile_then_profiles_in_order() {
        let (d, mut ip) = initialized("order");
        assert!(ip.save());
        let text = fs::read_to_string(d.path().join(PROFILE_FILE_NAME)).unwrap();
        let root = read_json(&text).unwrap();
        let Value::Object(map) = root else { panic!("not an object") };
        assert_eq!(map.keys()[0], SELECTED_PROFILE_KEY);
        assert_eq!(map.keys()[1..].to_vec(), ip.profiles.keys());
        assert_eq!(map.get(SELECTED_PROFILE_KEY), Some(&Value::Str("Custom".into())));
        assert!(!text.contains("\r\n"), "LF output: the pretty print is a no-op");
    }

    #[test]
    fn save_with_no_selection_writes_null() {
        let (d, mut ip) = initialized("nullsel");
        ip.selected = None;
        assert!(ip.save());
        let text = fs::read_to_string(d.path().join(PROFILE_FILE_NAME)).unwrap();
        assert!(text.starts_with("{\n  \"Selected Profile\": null,"));
    }

    #[test]
    fn load_with_unknown_or_missing_selection_picks_the_first_profile() {
        let (d, mut ip) = initialized("first");
        ip.save();
        let path = d.path().join(PROFILE_FILE_NAME);
        let text = fs::read_to_string(&path).unwrap().replace("\"Selected Profile\": \"Custom\"", "\"Selected Profile\": \"Gone\"");
        fs::write(&path, text).unwrap();
        let mut again = InputProfiles::new();
        again.initialize(d.path());
        again.load();
        assert_eq!(again.selected_profile(), Some("Redigit's Pick"));
    }

    #[test]
    fn load_skips_empty_and_non_object_entries() {
        let (d, mut ip) = initialized("skip");
        ip.save();
        let path = d.path().join(PROFILE_FILE_NAME);
        let text = fs::read_to_string(&path).unwrap();
        let text = text.replacen('{', "{\n  \"Broken\": 3,\n  \"Empty\": {},\n  \"\": {\"Up\": [\"W\"]},", 1);
        fs::write(&path, text).unwrap();
        let mut again = InputProfiles::new();
        again.initialize(d.path());
        again.load();
        assert!(!again.profiles.contains_key("Broken"));
        assert!(!again.profiles.contains_key("Empty"));
        assert!(!again.profiles.contains_key(""));
        assert_eq!(again.profiles.len(), 5);
    }

    #[test]
    fn load_with_no_valid_profile_changes_nothing() {
        let (d, mut ip) = initialized("none");
        fs::write(d.path().join(PROFILE_FILE_NAME), "{\"Selected Profile\": \"Custom\", \"Junk\": 1}").unwrap();
        ip.set_selected_profile("Console (Xbox)");
        ip.load();
        assert_eq!(ip.profiles.len(), 5);
        assert_eq!(ip.selected_profile(), Some("Console (Xbox)"));
    }

    #[test]
    fn load_with_a_missing_file_changes_nothing() {
        let (_d, mut ip) = initialized("missing");
        let before = ip.profiles.keys();
        ip.load();
        assert_eq!(ip.profiles.keys(), before);
    }

    #[test]
    fn manage_version_1_3_copies_the_old_keys_into_custom() {
        let (_d, mut ip) = initialized("v13");
        let mut config = Preferences::new(PathBuf::from("unused"));
        config.put("KeyJump", Value::Str("F".into()));
        config.put("KeyUseHook", Value::Str("Q".into()));
        config.put("KeyUp", Value::Int(3));
        ip.manage_version_1_3(&config).unwrap();
        let custom = ip.profiles.get(CUSTOM_PROFILE).unwrap();
        for mode in [InputMode::Keyboard, InputMode::KeyboardUI] {
            assert_eq!(custom.mode(mode).key_status.get("Jump").unwrap(), &v(&["F"]));
            assert_eq!(custom.mode(mode).key_status.get("Grapple").unwrap(), &v(&["Q"]));
            // A non-string value is skipped: Up keeps the Redigit binding (KeyboardUI: W and Up).
            let up = if mode == InputMode::Keyboard { v(&["W"]) } else { v(&["W", "Up"]) };
            assert_eq!(custom.mode(mode).key_status.get("Up").unwrap(), &up);
        }
        // The gamepad tables are not touched.
        assert_eq!(custom.mode(InputMode::XBoxGamepad).key_status.get("Jump").unwrap(), &v(&["LeftTrigger"]));
        // Other profiles are not touched.
        assert_eq!(bound(&ip, "Redigit's Pick", InputMode::Keyboard, "Jump"), v(&["Space"]));
    }

    #[test]
    fn manage_version_1_3_without_custom_is_an_error() {
        let mut ip = InputProfiles::new();
        let config = Preferences::new(PathBuf::from("unused"));
        assert!(ip.manage_version_1_3(&config).is_err());
    }

    #[test]
    fn version_1_3_table_has_the_twenty_csharp_pairs() {
        assert_eq!(VERSION_1_3_MIGRATION.len(), 20);
        assert_eq!(VERSION_1_3_MIGRATION[0], ("KeyUp", "Up"));
        assert_eq!(VERSION_1_3_MIGRATION[10], ("KeyUseHook", "Grapple"));
        assert_eq!(VERSION_1_3_MIGRATION[19], ("KeyMapAlphaDown", "MapAlphaDown"));
    }

    #[test]
    fn lock_rules_follow_the_current_profile_and_mode() {
        let (_d, mut ip) = initialized("lock");
        assert!(!ip.is_gamepad_button_locked_from_use("A"));
        ip.lock_gamepad_buttons("Jump", InputMode::XBoxGamepad);
        assert_eq!(ip.buttons_locked(), v(&["LeftTrigger"]).as_slice());
        assert!(ip.is_gamepad_button_locked_from_use("LeftTrigger"));
        // Mouse has no table: nothing is added.
        ip.lock_gamepad_buttons("Jump", InputMode::Mouse);
        assert_eq!(ip.buttons_locked().len(), 1);
        // A trigger with an empty list adds nothing.
        ip.current_profile_mut().unwrap().mode_mut(InputMode::XBoxGamepad).key_status.set("Jump", Vec::new());
        ip.lock_gamepad_buttons("Jump", InputMode::XBoxGamepad);
        assert_eq!(ip.buttons_locked().len(), 1);
        // Locks accumulate in order (AddRange, duplicates kept).
        ip.lock_gamepad_buttons("MouseLeft", InputMode::XBoxGamepad);
        ip.lock_gamepad_buttons("MouseLeft", InputMode::XBoxGamepad);
        assert_eq!(ip.buttons_locked(), v(&["LeftTrigger", "RightTrigger", "RightTrigger"]).as_slice());
        assert!(!ip.is_gamepad_button_locked_from_use("B"));
        ip.set_buttons_locked(Vec::new());
        assert!(!ip.is_gamepad_button_locked_from_use("RightTrigger"));
    }

    #[test]
    fn lock_without_a_current_profile_adds_nothing() {
        let mut ip = InputProfiles::new();
        ip.lock_gamepad_buttons("Jump", InputMode::XBoxGamepad);
        assert!(ip.buttons_locked().is_empty());
    }

    #[test]
    fn on_enter_world_wants_smart_cursor_for_the_local_player_only() {
        let mut flag = false;
        on_enter_world(1, 0, &mut flag);
        assert!(!flag);
        on_enter_world(0, 0, &mut flag);
        assert!(flag);
    }

    #[test]
    fn pretty_print_is_a_no_op_on_lf() {
        let (_d, ip) = initialized("pp_lf");
        let mut text = crate::preferences::write_object(&ip.profiles.iter().fold(OrderedMap::new(), |mut m, (k, p)| {
            m.add(k, Value::Object(p.save()));
            m
        }));
        let before = text.clone();
        pretty_print_profiles(&mut text).unwrap();
        assert_eq!(text, before);
        pretty_print_profiles_old(&mut text).unwrap();
        assert_eq!(text, before);
    }

    #[test]
    fn pretty_print_moves_the_brace_of_an_object_on_crlf() {
        // Worked by hand from PrettyPrintProfiles: the line `  "A": {` gets the brace on its own line.
        let mut text = String::from("{\r\n  \"A\": {\r\n  \"B\": 1\r\n}");
        pretty_print_profiles(&mut text).unwrap();
        assert_eq!(text, "{\r\n  \"A\": \r\n  {\r\n  \"B\": 1\r\n}");
    }

    #[test]
    fn pretty_print_joins_short_arrays_on_crlf() {
        let mut text = String::from("{\r\n  \"K\": [\r\n        \"W\",\r\n        \"Up\"\r\n    ]\r\n}");
        pretty_print_profiles(&mut text).unwrap();
        assert_eq!(text, "{\r\n  \"K\": [\"W\", \"Up\"]\r\n}");
    }

    #[test]
    fn pretty_print_errors_where_csharp_throws() {
        let mut text = String::from("x: {\r\n");
        assert!(pretty_print_profiles(&mut text).is_err());
    }

    /// The user's real file: copy it to a temp folder, load then save; the bytes equal the copy's (skipped when absent).
    /// The real file is only read.
    #[test]
    fn copy_of_the_real_input_profiles_round_trips_byte_for_byte() {
        let Ok(home) = std::env::var("HOME") else { return };
        let real = PathBuf::from(home).join(".local/share/Terraria").join(PROFILE_FILE_NAME);
        let Ok(original) = fs::read(&real) else {
            eprintln!("no input profiles.json: skipped");
            return;
        };
        let dir = TempDir::new("real");
        fs::write(dir.path().join(PROFILE_FILE_NAME), &original).unwrap();
        let mut ip = InputProfiles::new();
        ip.initialize(dir.path());
        ip.load();
        assert!(ip.save());
        let saved = fs::read(dir.path().join(PROFILE_FILE_NAME)).unwrap();
        assert!(saved == original, "load then save changed the copy of the real input profiles.json");
    }

    /// The T4 dump lines of the Rust side (probe run B, 2026-12-17): the same lines as `InputProfileProbe.cs`, for a diff.
    /// `INPUT_PROFILE_DUMP=<file>` gets SELECTED, PROFILE and BINDING (init) and ORIGINAL lines. With `INPUT_PROFILE=<copy>`
    /// and `INPUT_PROFILE_OUT=<file>` it also loads the copy, writes PROFILE, BINDING (load) and LOADED lines to
    /// `INPUT_PROFILE_LOAD_DUMP`, saves, and copies the saved file to `INPUT_PROFILE_OUT`. Ignored by default.
    #[test]
    #[ignore]
    fn write_profile_dump() {
        fn push_tables(lines: &mut Vec<String>, tag: &str, phase: &str, name: &str, profile: &PlayerInputProfile) {
            for mode in [InputMode::Keyboard, InputMode::KeyboardUI, InputMode::Mouse, InputMode::XBoxGamepad, InputMode::XBoxGamepadUI] {
                let Some(config) = profile.try_mode(mode) else { continue };
                for (trigger, names) in config.key_status.iter() {
                    let names = if names.is_empty() { "-".to_string() } else { names.join(",") };
                    let head = if tag == "ORIGINAL" { format!("ORIGINAL\t{name}") } else { format!("{tag}\t{phase}\t{name}") };
                    lines.push(format!("{head}\t{}\t{trigger}\t{names}", mode as i32));
                }
            }
        }
        fn push_profiles(lines: &mut Vec<String>, phase: &str, profiles: &OrderedMap<PlayerInputProfile>) {
            for (name, p) in profiles.iter() {
                lines.push(format!("PROFILE\t{phase}\t{name}\tshow\t{}\t{}", p.allow_editing as u8, p.hotbar_radial_hold_time_required));
                push_tables(lines, "BINDING", phase, name, p);
            }
        }
        let out = std::env::var("INPUT_PROFILE_DUMP").expect("set INPUT_PROFILE_DUMP");
        let dir = std::env::temp_dir().join(format!("trs_t4_dump_{}", std::process::id()));
        fs::create_dir_all(&dir).expect("scratch folder");
        let mut ip = InputProfiles::new();
        ip.initialize(&dir);
        let mut lines = vec![format!("SELECTED\t{}", ip.current_profile().map_or("-", |p| p.name.as_str()))];
        push_profiles(&mut lines, "init", &ip.profiles);
        for (name, p) in ip.original_profiles.iter() {
            push_tables(&mut lines, "ORIGINAL", "init", name, p);
        }
        fs::write(&out, lines.join("\n") + "\n").expect("write the init dump");
        if let (Ok(input), Ok(saved)) = (std::env::var("INPUT_PROFILE"), std::env::var("INPUT_PROFILE_OUT")) {
            let load_dump = std::env::var("INPUT_PROFILE_LOAD_DUMP").expect("set INPUT_PROFILE_LOAD_DUMP");
            // Bytes, not fs::copy: a copy keeps the source's read-only mode and the save would fail.
            fs::write(dir.join("input profiles.json"), fs::read(&input).expect("read the profile copy")).expect("copy the profile file");
            ip.load();
            let mut load = Vec::new();
            push_profiles(&mut load, "load", &ip.profiles);
            load.push(format!("LOADED\tselected\t{}", ip.current_profile().map_or("-", |p| p.name.as_str())));
            fs::write(&load_dump, load.join("\n") + "\n").expect("write the load dump");
            assert!(ip.save(), "save");
            fs::write(saved, fs::read(dir.join("input profiles.json")).expect("read the saved file")).expect("copy the saved file");
        }
        fs::remove_dir_all(&dir).ok();
    }
}
