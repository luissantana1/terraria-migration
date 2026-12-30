//! Plan 72, 10a.12 (decision 130, G11): the client reads and writes `config.json` in vanilla's own keys and format
//! (`Main.LoadSettings` and `Main.SaveSettings`, Main.cs 4194 and 4353), through `trs_input::preferences::Preferences` (the hand-written
//! reader and writer that reproduces Newtonsoft's output). Settings carry over between the vanilla game and the port.
//!
//! What is read and written: the keys that `MenuSettings` holds (the volumes, the cursor colours, the smart cursor, the display and
//! effects rows, the in-game options), `DisplayWidth` and `DisplayHeight` and `Fullscreen` (the window). Every other key of the file is
//! kept as it is (vanilla writes the whole list; the port merges, so a key it does not own, the client UUID, the Razer profile, the secret
//! seeds, the language, survives). A key the file does not have keeps the client's value. The first write of a run copies the file to
//! `config.json.trs-bak` (a copy of what vanilla last wrote), once.
//!
//! The file is `TRS_CONFIG` if set, else `config.json` in `TRS_SAVE_DIR`. Without either the client READS vanilla's
//! `~/.local/share/Terraria/config.json` but never writes (the run is read-only; plan 72, 10a.12 close-out 2a), and every write
//! goes through `trs_saveguard`, which refuses the real saves even when `TRS_CONFIG` names them unless `TRS_ALLOW_REAL_SAVES=1`.
//! `TRS_CONFIG_WRITE=0` keeps the run read-only.

use std::path::{Path, PathBuf};

use trs_input::preferences::{Preferences, Value};
use trs_ui::menu_modes_g::LockOnMode;
use trs_ui::menu::{DoorOpeningPreference, MenuSettings, PortraitPreference};

/// The lighting modes in `Lighting.Mode` order (`LightMode`: White, Retro, Trippy, Color), the key suffix of `UI.LightMode_`.
pub const LIGHT_MODE_KEYS: [&str; 4] = ["White", "Retro", "Trippy", "Color"];

/// The file the environment names explicitly (`TRS_CONFIG`, else `TRS_SAVE_DIR/config.json`): the only file a run may write.
pub fn config_write_path() -> Option<PathBuf> {
    config_write_path_from(std::env::var_os("TRS_CONFIG"), std::env::var_os("TRS_SAVE_DIR"))
}

fn config_write_path_from(config: Option<std::ffi::OsString>, save_dir: Option<std::ffi::OsString>) -> Option<PathBuf> {
    if let Some(p) = config.filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    save_dir.filter(|p| !p.is_empty()).map(|d| Path::new(&d).join("config.json"))
}

/// The file the run reads: [`config_write_path`], else vanilla's `~/.local/share/Terraria/config.json` (read only), or `None`
/// without a home directory.
pub fn config_path() -> Option<PathBuf> {
    config_write_path().or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share/Terraria/config.json")))
}

/// The window values of the file: the size and whether it was fullscreen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowFacts {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
}

/// What a save writes of the window (plan 72, 10a.12 close-out 2e): the keys are written only when the run changed them, so a
/// transient `TRS_WINDOW` or `TRS_WINDOW_MODE` of a preview run does not overwrite the user's saved size or fullscreen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowSave {
    pub facts: WindowFacts,
    /// Write `DisplayWidth` and `DisplayHeight` (the window was resized in the run; never while fullscreen: vanilla keeps the
    /// windowed size).
    pub write_size: bool,
    /// Write `Fullscreen` (the run started from the config's value with `TRS_WINDOW_MODE=config`, or the player toggled it).
    pub write_fullscreen: bool,
    /// The size picked for the full screen (None: the screen's own).
    pub full_size: Option<(u32, u32)>,
}

impl WindowSave {
    /// Both keys, as the tests and a plain save write them.
    pub fn all(facts: WindowFacts) -> WindowSave {
        WindowSave { facts, write_size: true, write_fullscreen: true, full_size: None }
    }
}

/// The key that says the port wrote the file with the right defaults.
const MARK: &str = "TerrariaPortSettings";
/// No splash at the start (not one of vanilla's keys).
const SKIP_SPLASH: &str = "SkipSplash";
const SHOW_FPS: &str = "ShowFps";
/// The size picked for the full screen. The original has one size for both; the port keeps the window's apart (not vanilla's keys).
const FULL_SIZE: [&str; 2] = ["FullscreenWidth", "FullscreenHeight"];

/// The settings file of one run.
pub struct SettingsFile {
    prefs: Preferences,
    loaded: bool,
    write: bool,
    backed_up: bool,
}

fn portrait_to_vanilla(p: PortraitPreference) -> i64 {
    match p {
        PortraitPreference::Detailed => 0,
        PortraitPreference::CloseUp => 1,
        PortraitPreference::FullBodyRetro => 2,
        PortraitPreference::Disabled => 3,
    }
}

fn portrait_from_vanilla(v: i32) -> Option<PortraitPreference> {
    Some(match v {
        0 => PortraitPreference::Detailed,
        1 => PortraitPreference::CloseUp,
        2 => PortraitPreference::FullBodyRetro,
        3 => PortraitPreference::Disabled,
        _ => return None,
    })
}

fn door_to_vanilla(d: DoorOpeningPreference) -> i64 {
    match d {
        DoorOpeningPreference::EnabledForEverything => 2,
        DoorOpeningPreference::EnabledForGamepadOnly => 1,
        DoorOpeningPreference::Disabled => 0,
    }
}

fn door_from_vanilla(v: i32) -> Option<DoorOpeningPreference> {
    Some(match v {
        0 => DoorOpeningPreference::Disabled,
        1 => DoorOpeningPreference::EnabledForGamepadOnly,
        2 => DoorOpeningPreference::EnabledForEverything,
        _ => return None,
    })
}

impl SettingsFile {
    /// Opens (and reads, when it exists) the file at `path`. `write` false keeps the run read-only.
    pub fn open(path: impl Into<PathBuf>, write: bool) -> Self {
        let mut prefs = Preferences::new(path);
        let loaded = prefs.load();
        SettingsFile { prefs, loaded, write, backed_up: false }
    }

    /// The file of the environment (see [`config_path`]); `None` without a path.
    pub fn from_env() -> Option<Self> {
        let write = std::env::var("TRS_CONFIG_WRITE").map_or(true, |v| v != "0");
        // Writing needs an explicit path; the fallback to the real config is read only.
        match config_write_path() {
            Some(p) => Some(Self::open(p, write)),
            None => config_path().map(|p| Self::open(p, false)),
        }
    }

    pub fn path(&self) -> &Path {
        self.prefs.path()
    }

    /// True when the file existed and was read.
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    /// Whether the player's interface scale is in the file (`shouldSetDefaultUIScale` when not).
    pub fn has_ui_scale(&self) -> bool {
        self.prefs.contains("UIScale") && (self.prefs.contains(MARK) || self.prefs.contains("LastLaunchedVersion"))
    }

    /// `Fullscreen`, when the file has it.
    pub fn fullscreen(&self) -> Option<bool> {
        self.prefs.contains("Fullscreen").then(|| self.prefs.get_bool("Fullscreen", false))
    }

    /// The size picked for the full screen.
    pub fn full_size(&self) -> Option<(u32, u32)> {
        let [w, h] = FULL_SIZE.map(|k| self.prefs.get_i32(k, 0));
        (w >= 800 && h >= 600).then_some((w as u32, h as u32))
    }

    /// The window values, when the file holds them.
    pub fn window(&self) -> Option<WindowFacts> {
        let p = &self.prefs;
        if !p.contains("DisplayWidth") || !p.contains("DisplayHeight") {
            return None;
        }
        let (w, h) = (p.get_i32("DisplayWidth", 0), p.get_i32("DisplayHeight", 0));
        if w < 320 || h < 240 {
            return None;
        }
        Some(WindowFacts { width: w as u32, height: h as u32, fullscreen: p.get_bool("Fullscreen", false) })
    }

    /// The saved `Language` (a culture name such as `en-US`, or a legacy number in an old file), `None` when the file has none
    /// (vanilla then asks for the language on the first run, `_needsLanguageSelect`).
    pub fn language(&self) -> Option<String> {
        self.prefs.contains("Language").then(|| self.prefs.get_string("Language", "en-US"))
    }

    /// Step 11e: smooth motion above 60 Hz ([`crate::smooth`]); off when the file does not say so. A save keeps the key.
    pub fn smooth_motion(&self) -> bool {
        self.prefs.get_bool(crate::smooth::CONFIG_KEY, false)
    }

    /// The splash is left out at the start; false when the file does not say so.
    pub fn skip_splash(&self) -> bool {
        self.prefs.get_bool(SKIP_SPLASH, false)
    }

    /// `configuration.Put("Language", Language.ActiveCulture.Name)`: the new culture goes into the object; the next save writes it.
    pub fn set_language(&mut self, culture: &str) {
        self.prefs.put("Language", Value::Str(culture.to_string()));
    }

    /// `Main.LoadSettings`: the file's values over `s` (a key the file lacks leaves the field as it is).
    pub fn apply_to(&self, s: &mut MenuSettings) {
        let p = &self.prefs;
        let b = |k: &str, f: &mut bool| {
            if p.contains(k) {
                *f = p.get_bool(k, *f);
            }
        };
        let i = |k: &str, f: &mut i32| {
            if p.contains(k) {
                *f = p.get_i32(k, *f);
            }
        };
        let fl = |k: &str, f: &mut f32| {
            if p.contains(k) {
                *f = p.get_f32(k, *f);
            }
        };
        // A file our first versions made: what the player had not set was written as "off". The sizes and the volumes are right in it.
        let ours_old = !p.contains("LastLaunchedVersion") && !p.contains(MARK);
        if ours_old && p.contains("SettingsEnabled_TilesSwayInWind") {
            fl("VolumeMusic", &mut s.music_volume);
            fl("VolumeSound", &mut s.sound_volume);
            fl("VolumeAmbient", &mut s.ambient_volume);
            return;
        }
        b("AutoSave", &mut s.auto_save);
        b("AutoPause", &mut s.auto_pause);
        b("MapEnabled", &mut s.map_enabled);
        b("PlayWhenUnfocused", &mut s.play_when_unfocused);
        b(SKIP_SPLASH, &mut s.skip_splash);
        b(SHOW_FPS, &mut s.show_fps);
        b("ShowItemText", &mut s.show_item_text);
        b("CraftFromNearbyChests", &mut s.craft_from_nearby_chests);
        for (k, f) in [("CraftingControlMode", &mut s.classic_crafting_grid), ("StackToChestsPreferredMode", &mut s.smart_stack_to_chests)] {
            let mut v = *f as i32;
            i(k, &mut v);
            *f = v == 1;
        }
        i("InvasionBarMode", &mut s.invasion_progress_mode);
        s.team_name_plate_distance = p.contains("TeamNameplateDistance").then(|| p.get_i32("TeamNameplateDistance", 2000));
        b("PlacementPreview", &mut s.placement_preview);
        b("HighlightNewItems", &mut s.highlight_new_items);
        b("MouseShowBuildingGrid", &mut s.mouse_show_building_grid);
        b("GamepadDisableInstructionsDisplay", &mut s.gamepad_disable_instructions_display);
        if p.contains("MinimapFrame") {
            s.minimap_frame_key = p.get_string("MinimapFrame", &s.minimap_frame_key);
        }
        if p.contains("PlayerResourcesSet") {
            s.resource_set_key = p.get_string("PlayerResourcesSet", &s.resource_set_key);
        }
        if p.contains("PortraitPreference") {
            if let Some(v) = portrait_from_vanilla(p.get_i32("PortraitPreference", -1)) {
                s.portrait_preference = v;
            }
        }
        b("ShowBossBarHealthText", &mut s.boss_life_text);
        b("FlashyEffectsInterface", &mut s.flashy_effects_interface);
        i("FrameSkipMode", &mut s.frame_skip_mode);
        if p.contains("LightingMode") {
            if let Some(k) = LIGHT_MODE_KEYS.get(p.get_i32("LightingMode", -1).max(0) as usize).filter(|_| p.get_i32("LightingMode", -1) >= 0) {
                s.light_mode_key = (*k).to_string();
            }
        }
        i("GraphicsQuality", &mut s.qa_style);
        b("BackgroundEnabled", &mut s.background_enabled);
        b("GoreVisualsAllowed", &mut s.child_safety_disabled);
        b("SettingsEnabled_MinersWobble", &mut s.miners_wobble);
        b("SettingsEnabled_TilesSwayInWind", &mut s.tiles_sway_in_wind);
        b("UseStormEffect", &mut s.use_storm_effects);
        b("ForegroundSunlightEffects", &mut s.foreground_sunlight_effects);
        b("UseHeatDistortion", &mut s.use_heat_distortion);
        i("WaveQuality", &mut s.wave_quality);
        b("UseScreenShake", &mut s.use_screen_shake);
        b("FlashyEffectsWorld", &mut s.flashy_effects_world);
        b("ReverseUpDownForArmorSetBonuses", &mut s.reversed_up_down_armor_set_bonuses);
        b("DisableQuickTrash", &mut s.disable_quick_trash);
        b("DisableLeftShiftTrashCan", &mut s.disable_left_shift_trash_can);
        fl("VolumeMusic", &mut s.music_volume);
        fl("VolumeSound", &mut s.sound_volume);
        fl("VolumeAmbient", &mut s.ambient_volume);
        if p.contains("Zoom") {
            fl("Zoom", &mut s.game_zoom_target);
            s.game_view_zoom = s.game_zoom_target;
        }
        if p.contains("UIScale") {
            fl("UIScale", &mut s.ui_scale_wanted);
            s.ui_scale = s.ui_scale_wanted;
        }
        fl("MapScale", &mut s.map_scale);
        if p.contains("DoorAutoOpeningMode") {
            if let Some(v) = door_from_vanilla(p.get_i32("DoorAutoOpeningMode", -1)) {
                s.door_opening_preference = v;
            }
        }
        if p.contains("HoverControlMode") {
            s.hover_control_hold = p.get_i32("HoverControlMode", 0) == 0;
        }
        b("SettingsEnabled_AutoReuseAllItems", &mut s.auto_reuse_all_items);
        b("SettingsEnabled_OpaqueBoxBehindTooltips", &mut s.opaque_box_behind_tooltips);
        if let Some(Value::Object(m)) = p.value("MouseColor") {
            let c = |k: &str, d: u8| match m.get(k) {
                Some(Value::Int(v)) => (*v).clamp(0, 255) as u8,
                _ => d,
            };
            s.mouse_colour = [c("R", s.mouse_colour[0]), c("G", s.mouse_colour[1]), c("B", s.mouse_colour[2]), 255];
        }
        if let Some(Value::Object(m)) = p.value("MouseBorderColor") {
            let c = |k: &str, d: u8| match m.get(k) {
                Some(Value::Int(v)) => (*v).clamp(0, 255) as u8,
                _ => d,
            };
            s.mouse_border_colour = [c("R", s.mouse_border_colour[0]), c("G", s.mouse_border_colour[1]), c("B", s.mouse_border_colour[2]), c("A", s.mouse_border_colour[3])];
        }
        b("SmartCursorToggle", &mut s.smart_cursor_toggle_mode);
        if p.contains("LockOnPriority") {
            // Main.cs 4588: 0 (`FocusTarget`) is read as `ThreeDS`.
            s.lock_on = if p.get_i32("LockOnPriority", 2) == 1 { LockOnMode::TargetClosest } else { LockOnMode::ThreeDS };
        }
        b("UseSmartAxeAfterSmartPickaxe", &mut s.smart_axe_after_pickaxe);
        b("UseSmartCursorForCommonBlocks", &mut s.smart_blocks_enabled);
        i("BackgroundParallax", &mut s.bg_scroll);
    }

    /// `Main.SaveSettings`: `s` and the window into the object, then the file. False when the run is read-only or the write failed.
    pub fn save(&mut self, s: &MenuSettings, window: Option<WindowSave>) -> bool {
        if !self.write {
            return false;
        }
        let put_b = |p: &mut Preferences, k: &str, v: bool| p.put(k, Value::Bool(v));
        let put_i = |p: &mut Preferences, k: &str, v: i64| p.put(k, Value::Int(v));
        let put_f = |p: &mut Preferences, k: &str, v: f32| p.put(k, Value::Single(v));
        let p = &mut self.prefs;
        put_i(p, MARK, 1);
        put_b(p, "MapEnabled", s.map_enabled);
        put_i(p, "InvasionBarMode", s.invasion_progress_mode as i64);
        put_b(p, "AutoSave", s.auto_save);
        put_b(p, "AutoPause", s.auto_pause);
        put_b(p, "PlacementPreview", s.placement_preview);
        put_b(p, "GoreVisualsAllowed", s.child_safety_disabled);
        put_f(p, "VolumeSound", s.sound_volume);
        put_f(p, "VolumeAmbient", s.ambient_volume);
        put_f(p, "VolumeMusic", s.music_volume);
        if let Some(ws) = window {
            let w = ws.facts;
            if ws.write_fullscreen {
                put_b(p, "Fullscreen", w.fullscreen);
            }
            if ws.write_fullscreen {
                let (fw, fh) = ws.full_size.unwrap_or((0, 0));
                put_i(p, FULL_SIZE[0], fw as i64);
                put_i(p, FULL_SIZE[1], fh as i64);
            }
            if ws.write_size && !w.fullscreen {
                put_i(p, "DisplayWidth", w.width as i64);
                put_i(p, "DisplayHeight", w.height as i64);
            }
        }
        put_i(p, "GraphicsQuality", s.qa_style as i64);
        put_b(p, "BackgroundEnabled", s.background_enabled);
        put_i(p, "FrameSkipMode", s.frame_skip_mode as i64);
        if let Some(k) = LIGHT_MODE_KEYS.iter().position(|k| *k == s.light_mode_key) {
            put_i(p, "LightingMode", k as i64);
        }
        put_i(p, "BackgroundParallax", s.bg_scroll as i64);
        put_b(p, "ShowItemText", s.show_item_text);
        put_b(p, "UseSmartCursorForCommonBlocks", s.smart_blocks_enabled);
        put_b(p, "UseSmartAxeAfterSmartPickaxe", s.smart_axe_after_pickaxe);
        put_b(p, "SmartCursorToggle", s.smart_cursor_toggle_mode);
        put_i(p, "LockOnPriority", s.lock_on as i64);
        put_b(p, "DisableLeftShiftTrashCan", s.disable_left_shift_trash_can);
        put_b(p, "DisableQuickTrash", s.disable_quick_trash);
        put_b(p, "HighlightNewItems", s.highlight_new_items);
        put_b(p, "ReverseUpDownForArmorSetBonuses", s.reversed_up_down_armor_set_bonuses);
        put_b(p, "MouseShowBuildingGrid", s.mouse_show_building_grid);
        put_b(p, "GamepadDisableInstructionsDisplay", s.gamepad_disable_instructions_display);
        put_b(p, "SettingsEnabled_MinersWobble", s.miners_wobble);
        put_b(p, "SettingsEnabled_OpaqueBoxBehindTooltips", s.opaque_box_behind_tooltips);
        put_b(p, "SettingsEnabled_TilesSwayInWind", s.tiles_sway_in_wind);
        put_b(p, "SettingsEnabled_AutoReuseAllItems", s.auto_reuse_all_items);
        put_b(p, "UseStormEffect", s.use_storm_effects);
        put_b(p, "UseHeatDistortion", s.use_heat_distortion);
        put_b(p, "ForegroundSunlightEffects", s.foreground_sunlight_effects);
        put_i(p, "WaveQuality", s.wave_quality as i64);
        let mut mc = trs_input::triggers::OrderedMap::new();
        for (k, v) in [("R", s.mouse_colour[0]), ("G", s.mouse_colour[1]), ("B", s.mouse_colour[2])] {
            mc.add(k, Value::Int(v as i64));
        }
        p.put("MouseColor", Value::Object(mc));
        let mut mb = trs_input::triggers::OrderedMap::new();
        for (k, v) in [("R", s.mouse_border_colour[0]), ("G", s.mouse_border_colour[1]), ("B", s.mouse_border_colour[2]), ("A", s.mouse_border_colour[3])] {
            mb.add(k, Value::Int(v as i64));
        }
        p.put("MouseBorderColor", Value::Object(mb));
        put_f(p, "Zoom", s.game_zoom_target);
        put_f(p, "UIScale", s.ui_scale_wanted);
        put_f(p, "MapScale", s.map_scale);
        put_i(p, "DoorAutoOpeningMode", door_to_vanilla(s.door_opening_preference));
        put_i(p, "HoverControlMode", if s.hover_control_hold { 0 } else { 1 });
        put_b(p, "FlashyEffectsWorld", s.flashy_effects_world);
        put_b(p, "FlashyEffectsInterface", s.flashy_effects_interface);
        put_b(p, "PlayWhenUnfocused", s.play_when_unfocused);
        put_b(p, SKIP_SPLASH, s.skip_splash);
        put_b(p, SHOW_FPS, s.show_fps);
        put_b(p, "CraftFromNearbyChests", s.craft_from_nearby_chests);
        put_i(p, "CraftingControlMode", s.classic_crafting_grid as i64);
        put_i(p, "StackToChestsPreferredMode", s.smart_stack_to_chests as i64);
        put_b(p, "UseScreenShake", s.use_screen_shake);
        put_i(p, "PortraitPreference", portrait_to_vanilla(s.portrait_preference));
        if !s.minimap_frame_key.is_empty() {
            p.put("MinimapFrame", Value::Str(s.minimap_frame_key.clone()));
        }
        if !s.resource_set_key.is_empty() {
            p.put("PlayerResourcesSet", Value::Str(s.resource_set_key.clone()));
        }
        put_b(p, "ShowBossBarHealthText", s.boss_life_text);
        let path = p.path().to_path_buf();
        if !self.backed_up && path.exists() {
            let bak = path.with_file_name("config.json.trs-bak");
            if !bak.exists() {
                let _ = trs_saveguard::copy(&path, &bak);
            }
            self.backed_up = true;
        }
        self.prefs.save(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str, text: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("trs-config-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.json");
        std::fs::write(&p, text).unwrap();
        p
    }

    const FILE: &str = "{\n  \"AutoSave\": false,\n  \"VolumeSound\": 0.5,\n  \"VolumeMusic\": 1.0,\n  \"ClientUUID\": \"abc\",\n  \"Fullscreen\": true,\n  \"DisplayWidth\": 1920,\n  \"DisplayHeight\": 1080,\n  \"LightingMode\": 3,\n  \"PortraitPreference\": 2,\n  \"DoorAutoOpeningMode\": 2,\n  \"MouseColor\": {\n    \"R\": 1,\n    \"G\": 2,\n    \"B\": 3\n  },\n  \"UIScale\": 1.12,\n  \"SecretSeeds\": []\n}";

    #[test]
    fn the_file_values_land_in_the_settings_and_the_missing_keys_keep_the_client_values() {
        let p = scratch("read", FILE);
        let f = SettingsFile::open(&p, true);
        assert!(f.loaded());
        let mut s = MenuSettings { auto_save: true, map_enabled: true, ..MenuSettings::default() };
        f.apply_to(&mut s);
        assert!(!s.auto_save, "the file says false");
        assert!(s.map_enabled, "the file has no MapEnabled");
        assert_eq!((s.sound_volume, s.music_volume), (0.5, 1.0));
        assert_eq!(s.light_mode_key, "Color");
        assert_eq!(s.portrait_preference, PortraitPreference::FullBodyRetro);
        assert_eq!(s.door_opening_preference, DoorOpeningPreference::EnabledForEverything);
        assert_eq!(s.mouse_colour, [1, 2, 3, 255]);
        assert_eq!((s.ui_scale_wanted, s.ui_scale), (1.12, 1.12));
        assert_eq!(f.window(), Some(WindowFacts { width: 1920, height: 1080, fullscreen: true }));
    }

    #[test]
    fn the_splash_shows_until_the_player_turns_it_off() {
        let p = scratch("splash", FILE);
        let mut f = SettingsFile::open(&p, true);
        assert!(!f.skip_splash());
        let mut s = MenuSettings::default();
        f.apply_to(&mut s);
        (s.skip_splash, s.show_fps) = (true, true);
        assert!(f.save(&s, None));
        let f = SettingsFile::open(&p, true);
        let mut s = MenuSettings::default();
        f.apply_to(&mut s);
        assert!(f.skip_splash() && s.skip_splash && s.show_fps);
    }

    #[test]
    fn a_save_keeps_the_unknown_keys_and_the_key_order_and_writes_vanillas_format() {
        let p = scratch("save", FILE);
        let mut f = SettingsFile::open(&p, true);
        let mut s = MenuSettings::default();
        f.apply_to(&mut s);
        s.sound_volume = 0.25;
        s.auto_save = true;
        assert!(f.save(&s, Some(WindowSave::all(WindowFacts { width: 1280, height: 720, fullscreen: false }))));
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("\"ClientUUID\": \"abc\""), "an unowned key survives");
        assert!(text.contains("\"SecretSeeds\": []"));
        assert!(text.contains("\"VolumeSound\": 0.25,"), "a float is written as vanilla's R format");
        assert!(text.contains("\"VolumeMusic\": 1.0,"));
        assert!(text.contains("\"AutoSave\": true,"));
        assert!(text.contains("\"DisplayWidth\": 1280,") && text.contains("\"Fullscreen\": false,"));
        assert!(text.find("\"AutoSave\"").unwrap() < text.find("\"ClientUUID\"").unwrap(), "the file's key order is kept");
        assert!(p.with_file_name("config.json.trs-bak").exists(), "the first write keeps a copy of the file");
        // The written file reads back to the same settings.
        let g = SettingsFile::open(&p, true);
        let mut t = MenuSettings::default();
        g.apply_to(&mut t);
        assert_eq!((t.sound_volume, t.auto_save, t.light_mode_key.as_str()), (0.25, true, "Color"));
    }

    #[test]
    fn an_unchanged_save_of_a_vanilla_file_is_byte_equal_for_the_keys_it_owns() {
        // A file with only owned keys, in values the settings round trip exactly.
        let p = scratch("same", "{\n  \"AutoSave\": true,\n  \"VolumeSound\": 0.5\n}");
        let mut f = SettingsFile::open(&p, true);
        let mut s = MenuSettings::default();
        f.apply_to(&mut s);
        let before = std::fs::read_to_string(&p).unwrap();
        assert!(f.save(&s, None));
        let after = std::fs::read_to_string(&p).unwrap();
        assert!(after.starts_with(&before[..before.len() - 2]), "{after}");
    }

    #[test]
    fn only_an_explicit_path_is_a_write_path() {
        use std::ffi::OsString;
        let o = |s: &str| Some(OsString::from(s));
        assert_eq!(config_write_path_from(o("/s/c.json"), o("/d")), Some(PathBuf::from("/s/c.json")));
        assert_eq!(config_write_path_from(None, o("/d")), Some(PathBuf::from("/d/config.json")));
        assert_eq!(config_write_path_from(o(""), o("")), None, "no fallback to the real config for writes");
        assert_eq!(config_write_path_from(None, None), None);
    }

    #[test]
    fn a_save_to_the_real_save_folder_is_refused_and_creates_nothing() {
        // A fake home: the folder `.local/share/Terraria` is protected wherever it is.
        let home = std::env::temp_dir().join(format!("trs-config-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let p = home.join(".local/share/Terraria/config.json");
        let mut f = SettingsFile::open(&p, true);
        assert!(!f.save(&MenuSettings::default(), None));
        assert!(!home.exists(), "the guard refuses before the folder is created");
        // The same folder name outside the protected path is fine.
        let q = home.join("slot/config.json");
        let mut g = SettingsFile::open(&q, true);
        assert!(g.save(&MenuSettings::default(), None));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn language_is_read_kept_and_written_on_change() {
        let p = scratch("lang", FILE);
        let mut f = SettingsFile::open(&p, true);
        assert_eq!(f.language(), None);
        f.set_language("de-DE");
        assert!(f.save(&MenuSettings::default(), None));
        let g = SettingsFile::open(&p, true);
        assert_eq!(g.language().as_deref(), Some("de-DE"));
        let text = std::fs::read_to_string(&p).unwrap();
        assert!(text.contains("\"Language\": \"de-DE\""), "{text}");
        assert!(text.contains("\"ClientUUID\": \"abc\""), "unowned keys survive");
    }

    #[test]
    fn window_keys_are_written_only_when_the_run_changed_them() {
        let p = scratch("win", FILE);
        let mut f = SettingsFile::open(&p, true);
        let facts = WindowFacts { width: 1000, height: 700, fullscreen: false };
        // A preview run (TRS_WINDOW and windowed by env): neither key is written, the file keeps the user's 1920x1080 fullscreen.
        assert!(f.save(&MenuSettings::default(), Some(WindowSave { facts, write_size: false, write_fullscreen: false, full_size: None })));
        let g = SettingsFile::open(&p, true);
        assert_eq!(g.window(), Some(WindowFacts { width: 1920, height: 1080, fullscreen: true }));
        // A resize writes the size only.
        assert!(f.save(&MenuSettings::default(), Some(WindowSave { facts, write_size: true, write_fullscreen: false, full_size: None })));
        assert_eq!(SettingsFile::open(&p, true).window(), Some(WindowFacts { width: 1000, height: 700, fullscreen: true }));
        // A toggle to fullscreen writes the flag and keeps the windowed size.
        let full = WindowFacts { width: 2560, height: 1440, fullscreen: true };
        assert!(f.save(&MenuSettings::default(), Some(WindowSave { facts: full, write_size: true, write_fullscreen: true, full_size: Some((1280, 720)) })));
        assert_eq!(SettingsFile::open(&p, true).full_size(), Some((1280, 720)));
        assert_eq!(SettingsFile::open(&p, true).window(), Some(WindowFacts { width: 1000, height: 700, fullscreen: true }));
        // Toggling back writes false.
        assert!(f.save(&MenuSettings::default(), Some(WindowSave { facts, write_size: false, write_fullscreen: true, full_size: None })));
        assert_eq!(SettingsFile::open(&p, true).full_size(), None);
        assert!(!SettingsFile::open(&p, true).window().unwrap().fullscreen);
    }

    #[test]
    fn a_read_only_run_writes_nothing() {
        let p = scratch("ro", FILE);
        let mut f = SettingsFile::open(&p, false);
        assert!(!f.save(&MenuSettings::default(), None));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), FILE);
    }
}
