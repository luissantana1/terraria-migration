//! The screen registry (plan 70, 8i part 1; mod-readiness: "screens as a registry, keyed by name"). One table for every screen
//! the 8g parts built: the `menuMode` branches of `Main.DrawMenu` (kind [`ScreenKind::MenuMode`]), the `UIState` screens of
//! `Main.MenuUI` ([`ScreenKind::MenuUiState`], opened with `MenuEvent::OpenMenuUiScreen(name)`) and the screens of
//! `Main.InGameUI` ([`ScreenKind::IngameUiState`], `IngameFancyUI.OpenUIState`). Each entry has a name, the module that draws
//! it, and whether it is in 1.0 (the ones that are out carry a reason).
//!
//! The existing flows are NOT rewired through this table: `menu_flow.rs` and `menu_modes_*` still dispatch on the `menuMode`
//! number and `OpenMenuUiScreen` still carries a string; the table is the checked list of what exists (tests below compare it
//! with the built code and with vanilla's `DrawMenu` chain). A mod registers a screen, or replaces the module of one, by name.

use crate::menu::{mode, mode_name};

impl ScreenKind {
    pub fn is_mode(self) -> bool {
        matches!(self, ScreenKind::MenuMode(_))
    }
}

/// How a screen is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenKind {
    /// A branch of the `DrawMenu` chain, selected by `Main.menuMode`.
    MenuMode(i32),
    /// A `UIState` of `Main.MenuUI` (menu mode 888 is its hand-off).
    MenuUiState,
    /// A `UIState` of `Main.InGameUI` (the fancy UI windows).
    IngameUiState,
}

/// One registered screen. A name is unique among the menu modes and, separately, among the `UIState` screens: vanilla has a
/// mode 1 "character_select" (the `menuMode` branch that opens the screen) and a `UIState` "character_select" (the screen).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenEntry {
    pub name: String,
    pub kind: ScreenKind,
    /// The module that draws it (a `trs_ui` file for vanilla's, `mod:<id>` for a mod's).
    pub module: String,
    /// `None` when the screen is in 1.0; the reason when it is out (hidden or not built).
    pub out_reason: Option<String>,
}

impl ScreenEntry {
    pub fn new(name: &str, kind: ScreenKind, module: &str) -> Self {
        ScreenEntry { name: name.to_string(), kind, module: module.to_string(), out_reason: None }
    }

    pub fn out(name: &str, kind: ScreenKind, module: &str, reason: &str) -> Self {
        ScreenEntry { out_reason: Some(reason.to_string()), ..ScreenEntry::new(name, kind, module) }
    }

    pub fn in_1_0(&self) -> bool {
        self.out_reason.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenError {
    /// A screen with this name exists.
    DuplicateName(String),
    /// Another screen has this menu mode number.
    DuplicateMode(i32),
    /// No screen has this name.
    Unknown(String),
}

/// The first number a mod's menu mode gets (above every vanilla `menuMode`, the largest is 1000001).
pub const MOD_MODE_START: i32 = 2_000_000;

/// The `menuMode` branches that are in 1.0: (value, module). The names come from [`crate::menu::MODE_NAMES`].
const MODE_MODULES: &[(i32, &str)] = &[
    (mode::START, "menu"),
    (mode::MENU_UI_STATE, "menu"),
    (mode::LANGUAGE_FIRST_RUN, "menu_flow"),
    (mode::LANGUAGE_OPTIONS, "menu_flow"),
    (mode::PASSWORD_REQUEST, "menu_flow"),
    (mode::CONNECTING, "menu_flow"),
    (mode::JOIN_WAIT, "menu_flow"),
    (mode::PASSWORD_HOST, "menu_flow"),
    (mode::CONNECTION_LOST, "menu_flow"),
    (mode::WORLD_BACKUP_PROMPT, "menu_flow"),
    (mode::WORLD_LOAD_FAILED, "menu_flow"),
    (mode::CONNECT, "menu_modes_c"),
    (mode::CONNECT_WAIT, "menu_modes_c"),
    (mode::MAIN, "menu_modes_c"),
    (mode::MODS, "menu_modes_c"),
    (mode::CHARACTER_SELECT, "menu_modes_c"),
    (mode::CHARACTER_OPTIONS, "menu_modes_c"),
    (mode::DIFFICULTY, "menu_modes_d"),
    (mode::CLOTHING, "menu_modes_d"),
    (mode::HAIR_STYLE, "menu_modes_d"),
    (mode::EYE_COLOR, "menu_modes_d"),
    (mode::SKIN_COLOR, "menu_modes_d"),
    (mode::SHIRT_COLOR, "menu_modes_d"),
    (mode::UNDERSHIRT_COLOR, "menu_modes_d"),
    (mode::PANTS_COLOR, "menu_modes_d"),
    (mode::SHOE_COLOR, "menu_modes_d"),
    (mode::CHARACTER_NAME, "menu_modes_d"),
    (mode::NO_BRANCH, "menu_modes_d"),
    (mode::DELETE_CHARACTER, "menu_modes_d"),
    (mode::CHARACTER_DISCARD, "menu_modes_e"),
    (mode::MULTIPLAYER, "menu_modes_e"),
    (mode::WORLD_DIFFICULTY, "menu_modes_e"),
    (mode::WORLD_EVIL, "menu_modes_e"),
    (mode::WORLD_NAME, "menu_modes_e"),
    (mode::WORLD_SEED, "menu_modes_e"),
    (mode::WORLD_LIST, "menu_modes_e"),
    (mode::WORLD_DELETE, "menu_modes_e"),
    (mode::CREDITS, "menu_modes_e"),
    (mode::SETTINGS, "menu_modes_f"),
    (mode::SETTINGS_GAMEPLAY, "menu_modes_f"),
    (mode::SETTINGS_INTERFACE, "menu_modes_f"),
    (mode::SETTINGS_VIDEO, "menu_modes_f"),
    (mode::SETTINGS_EFFECTS, "menu_modes_g"),
    (mode::SETTINGS_DISPLAY, "menu_modes_g"),
    (mode::SETTINGS_SMART_CURSOR, "menu_modes_g"),
    (mode::MOUSE_COLOUR, "menu_modes_g"),
    (mode::MOUSE_BORDER_COLOUR, "menu_modes_g"),
    (mode::SETTINGS_PAGE_26, "menu_modes_g"),
    (mode::SETTINGS_BACKGROUND_SCROLL, "menu_modes_g"),
    (mode::SETTINGS_CONTROLS, "menu_modes_g"),
    (mode::MULTIPLAYER_HUB, "menu_modes_h"),
    (mode::JOIN_IP, "menu_modes_h"),
    (mode::JOIN_PORT, "menu_modes_h"),
    (mode::WORLD_SIZE, "menu_modes_h"),
    (mode::CONNECT_STATUS, "menu_modes_h"),
    (mode::CONNECT_REJECTED, "menu_modes_h"),
];

/// The `menuMode` branches of `DrawMenu` that are out of 1.0: (value, name, reason).
pub const OUT_MODES: &[(i32, &str, &str)] = &[
    (27, "key_bindings_page", "out: rebinding is step 9 (user decision 2026-12-16; vanilla never writes 27)"),
    (272727, "map_key_bindings_page", "out: rebinding is step 9 (user decision 2026-12-16; vanilla never writes 272727)"),
    (889, "social_lobby", "out: the Steam lobby options need SocialAPI.Network (no social network in 1.0, user decision 2026-12-16)"),
];

/// The `UIState` screens: (name, kind, module, out reason or empty). Names of the menu's set are the strings of
/// `MenuEvent::OpenMenuUiScreen`.
const UI_SCREENS: &[(&str, ScreenKind, &str, &str)] = &[
    ("character_select", ScreenKind::MenuUiState, "character_select", ""),
    ("character_creation", ScreenKind::MenuUiState, "character_creation", ""),
    ("character_backup_confirmation", ScreenKind::MenuUiState, "character_creation", ""),
    ("world_select", ScreenKind::MenuUiState, "world_select", ""),
    ("world_creation", ScreenKind::MenuUiState, "world_creation", ""),
    ("world_creation_advanced", ScreenKind::MenuUiState, "world_creation_advanced", ""),
    ("world_creation_secret_seeds", ScreenKind::MenuUiState, "secret_seeds_list", ""),
    ("world_load", ScreenKind::MenuUiState, "world_load", ""),
    ("achievements", ScreenKind::MenuUiState, "achievements_menu", ""),
    ("manage_controls", ScreenKind::MenuUiState, "controls_screen", ""),
    // The port's own (plan 82, 14e-1).
    ("mods_manage", ScreenKind::MenuUiState, "cards", ""),
    ("mods_play", ScreenKind::MenuUiState, "cards", ""),
    ("mods_multiplayer", ScreenKind::MenuUiState, "cards", ""),
    ("mods_settings", ScreenKind::MenuUiState, "cards", ""),
    ("quality_of_life", ScreenKind::MenuUiState, "cards", ""),
    ("mods_controls", ScreenKind::MenuUiState, "controls_screen", ""),
    ("bestiary", ScreenKind::IngameUiState, "bestiary_screen", ""),
    ("emotes", ScreenKind::IngameUiState, "emote_menu", ""),
    ("creative_powers", ScreenKind::IngameUiState, "creative_powers_menu", ""),
    ("ingame_achievements", ScreenKind::IngameUiState, "achievements_menu", ""),
    ("ingame_manage_controls", ScreenKind::IngameUiState, "controls_screen", ""),
    ("workshop_hub", ScreenKind::MenuUiState, "-", "out: Workshop needs SocialAPI.Workshop (no social in 1.0)"),
    ("workshop_publish", ScreenKind::MenuUiState, "-", "out: Workshop publishing (no social in 1.0)"),
    ("resource_packs", ScreenKind::MenuUiState, "-", "out: resource packs are not in 1.0"),
    ("resource_pack_info", ScreenKind::MenuUiState, "-", "out: resource packs are not in 1.0"),
    ("reports_page", ScreenKind::MenuUiState, "-", "out: issue reporter (Workshop and Steam reports; not built)"),
    ("virtual_keyboard", ScreenKind::IngameUiState, "-", "out: dropped, the text box takes the OS keyboard (decision 127)"),
    ("gamepad_helper", ScreenKind::MenuUiState, "-", "out: gamepad link points are step 9"),
    ("debug_screens", ScreenKind::MenuUiState, "-", "out: vanilla's debug test states (UIDebugCommandsList, UIDebugLoadoutsList, UITextWrappingTest, UIWorldGenDebug)"),
];

/// The screens, in registration order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenRegistry {
    entries: Vec<ScreenEntry>,
    next_mod_mode: i32,
}

impl ScreenRegistry {
    pub fn empty() -> Self {
        ScreenRegistry { entries: Vec::new(), next_mod_mode: MOD_MODE_START }
    }

    /// Vanilla's screens: the `menuMode` branches (in 1.0 and out) and the `UIState` screens.
    pub fn vanilla() -> Self {
        let mut r = ScreenRegistry::empty();
        for (v, m) in MODE_MODULES {
            let name = mode_name(*v).expect("a registered mode has a name");
            r.register(ScreenEntry::new(name, ScreenKind::MenuMode(*v), m)).expect("vanilla names are unique");
        }
        for (v, name, why) in OUT_MODES {
            r.register(ScreenEntry::out(name, ScreenKind::MenuMode(*v), "-", why)).expect("vanilla names are unique");
        }
        for (name, kind, module, why) in UI_SCREENS {
            let e = if why.is_empty() { ScreenEntry::new(name, *kind, module) } else { ScreenEntry::out(name, *kind, module, why) };
            r.register(e).expect("vanilla names are unique");
        }
        r
    }

    pub fn entries(&self) -> &[ScreenEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The `UIState` screen of this name (menu or in-game).
    pub fn get(&self, name: &str) -> Option<&ScreenEntry> {
        self.entries.iter().find(|e| e.name == name && !e.kind.is_mode())
    }

    /// The `menuMode` branch of this name.
    pub fn get_mode(&self, name: &str) -> Option<&ScreenEntry> {
        self.entries.iter().find(|e| e.name == name && e.kind.is_mode())
    }

    fn find_index(&self, name: &str, mode_ns: bool) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name && e.kind.is_mode() == mode_ns)
    }

    /// The entry of a `menuMode` value.
    pub fn by_mode(&self, value: i32) -> Option<&ScreenEntry> {
        self.entries.iter().find(|e| e.kind == ScreenKind::MenuMode(value))
    }

    /// The `UIState` screens of the menu's `UserInterface`, by the string of `OpenMenuUiScreen`.
    pub fn menu_ui_screen(&self, name: &str) -> Option<&ScreenEntry> {
        self.get(name).filter(|e| e.kind == ScreenKind::MenuUiState)
    }

    /// Adds a screen (a mod's, or vanilla's at setup). The name, and a menu mode number, must be new.
    pub fn register(&mut self, entry: ScreenEntry) -> Result<(), ScreenError> {
        if self.find_index(&entry.name, entry.kind.is_mode()).is_some() {
            return Err(ScreenError::DuplicateName(entry.name));
        }
        if let ScreenKind::MenuMode(v) = entry.kind {
            if self.by_mode(v).is_some() {
                return Err(ScreenError::DuplicateMode(v));
            }
            if v >= self.next_mod_mode {
                self.next_mod_mode = v + 1;
            }
        }
        self.entries.push(entry);
        Ok(())
    }

    /// Registers a mod's menu mode under a new number (from [`MOD_MODE_START`]) and returns the number.
    pub fn register_mode(&mut self, name: &str, module: &str) -> Result<i32, ScreenError> {
        let v = self.next_mod_mode;
        self.register(ScreenEntry::new(name, ScreenKind::MenuMode(v), module))?;
        Ok(v)
    }

    /// Replaces the module that draws a screen (keeps its name, kind and place); returns the old module. The screen is in
    /// 1.0 afterwards (a mod that provides an out screen brings it back).
    pub fn replace_module(&mut self, name: &str, module: &str) -> Result<String, ScreenError> {
        self.replace_module_in(name, false, module)
    }

    /// [`ScreenRegistry::replace_module`] for a `menuMode` branch.
    pub fn replace_mode_module(&mut self, name: &str, module: &str) -> Result<String, ScreenError> {
        self.replace_module_in(name, true, module)
    }

    fn replace_module_in(&mut self, name: &str, mode_ns: bool, module: &str) -> Result<String, ScreenError> {
        let i = self.find_index(name, mode_ns).ok_or_else(|| ScreenError::Unknown(name.to_string()))?;
        let e = &mut self.entries[i];
        e.out_reason = None;
        Ok(std::mem::replace(&mut e.module, module.to_string()))
    }

    /// Removes a `UIState` screen; the entry is returned.
    pub fn remove(&mut self, name: &str) -> Result<ScreenEntry, ScreenError> {
        let i = self.find_index(name, false).ok_or_else(|| ScreenError::Unknown(name.to_string()))?;
        Ok(self.entries.remove(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::MODE_NAMES;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    fn src_files() -> Vec<(PathBuf, String)> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut v = Vec::new();
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().map_or(false, |x| x == "rs") && !p.ends_with("screen_registry.rs") {
                let s = std::fs::read_to_string(&p).unwrap();
                v.push((p, s));
            }
        }
        v.sort();
        v
    }

    /// The argument text of every call of `callee(` in `text` (up to the matching parenthesis).
    fn call_args<'a>(text: &'a str, callee: &str) -> Vec<&'a str> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some(i) = rest.find(callee) {
            let after = &rest[i + callee.len()..];
            let mut depth = 1;
            let mut end = after.len();
            for (j, c) in after.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = j;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            out.push(after[..end].trim());
            rest = &after[end.min(after.len())..];
        }
        out
    }

    fn pristine_main() -> Option<String> {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pristine/Terraria/Main.cs");
        std::fs::read_to_string(p).ok()
    }

    #[test]
    fn vanilla_registry_is_consistent() {
        let r = ScreenRegistry::vanilla();
        let names: BTreeSet<(bool, &str)> = r.entries().iter().map(|e| (e.kind.is_mode(), e.name.as_str())).collect();
        assert_eq!(names.len(), r.len(), "names are unique per namespace");
        let modes: Vec<i32> = r.entries().iter().filter_map(|e| if let ScreenKind::MenuMode(v) = e.kind { Some(v) } else { None }).collect();
        assert_eq!(modes.iter().collect::<BTreeSet<_>>().len(), modes.len(), "mode numbers are unique");
        // Every mode of MODE_NAMES (the existing name list) is a screen with the same name, in 1.0.
        for (v, n) in MODE_NAMES {
            let e = r.by_mode(*v).unwrap_or_else(|| panic!("mode {v} {n} is not registered"));
            assert_eq!(&e.name, n);
            assert!(e.in_1_0() && e.module != "-");
        }
        assert_eq!(modes.len(), MODE_NAMES.len() + OUT_MODES.len());
        for e in r.entries() {
            assert_eq!(e.in_1_0(), e.module != "-", "{}: in 1.0 exactly when a module draws it", e.name);
        }
    }

    #[test]
    fn modules_exist_as_files() {
        let files: BTreeSet<String> = src_files().iter().map(|(p, _)| p.file_stem().unwrap().to_string_lossy().into_owned()).collect();
        for e in ScreenRegistry::vanilla().entries() {
            if e.module != "-" {
                assert!(files.contains(&e.module), "{}: module {} is not a file of trs_ui/src", e.name, e.module);
            }
        }
    }

    #[test]
    fn every_open_menu_ui_screen_string_resolves() {
        let r = ScreenRegistry::vanilla();
        let mut seen = BTreeSet::new();
        for (p, s) in src_files() {
            for a in call_args(&s, "OpenMenuUiScreen(") {
                if let Some(name) = a.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
                    assert!(r.menu_ui_screen(name).is_some(), "{}: OpenMenuUiScreen(\"{name}\") is not a registered menu screen", p.display());
                    assert!(r.menu_ui_screen(name).unwrap().in_1_0(), "{name} is out");
                    seen.insert(name.to_string());
                }
            }
        }
        let want: BTreeSet<String> =
            ["achievements", "character_backup_confirmation", "character_select", "manage_controls", "mods_controls", "mods_manage", "mods_multiplayer", "mods_play", "mods_settings", "quality_of_life", "world_select"].iter().map(|s| s.to_string()).collect();
        assert_eq!(seen, want, "the strings the built code sends");
    }

    /// The constants named `NAME: i32 = N` in the crate (the `mode` module and local ones).
    fn int_consts() -> std::collections::HashMap<String, i32> {
        let mut m = std::collections::HashMap::new();
        let mut aliases = Vec::new();
        for (_, s) in src_files() {
            for line in s.lines() {
                let l = line.trim();
                let l = l.strip_prefix("pub(crate) ").or_else(|| l.strip_prefix("pub ")).unwrap_or(l);
                if let Some(rest) = l.strip_prefix("const ") {
                    if let Some((name, val)) = rest.split_once(": i32 = ") {
                        let val = val.trim_end_matches(';').trim();
                        if let Ok(v) = val.parse::<i32>() {
                            m.insert(name.to_string(), v);
                        } else if val.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit()) {
                            aliases.push((name.to_string(), val.to_string()));
                        }
                    }
                }
            }
        }
        for (a, b) in aliases {
            if let Some(v) = m.get(&b).copied() {
                m.insert(a, v);
            }
        }
        m
    }

    #[test]
    fn every_set_menu_mode_constant_resolves() {
        let r = ScreenRegistry::vanilla();
        let consts = int_consts();
        let mut values = BTreeSet::new();
        let mut dynamic = BTreeSet::new();
        for (p, s) in src_files() {
            for callee in ["set_mode(", "SetMenuMode("] {
                for a in call_args(&s, callee) {
                    let a = a.trim_start_matches("&");
                    if a.is_empty() || a == "_" || a.starts_with("i32") || a.contains(": i32") {
                        continue;
                    }
                    let v = if let Ok(v) = a.parse::<i32>() {
                        Some(v)
                    } else if let Some(n) = a.strip_prefix("mode::") {
                        Some(*consts.get(n).unwrap_or_else(|| panic!("{}: unknown constant {a}", p.display())))
                    } else {
                        consts.get(a).copied()
                    };
                    match v {
                        Some(v) => {
                            values.insert(v);
                        }
                        None => {
                            dynamic.insert(a.to_string());
                        }
                    }
                }
            }
        }
        // `world_list_item.rs` hands the play mode to the host as a field (`menu_mode: 30 or 10`, `WorldItemOut::Play`).
        values.insert(30);
        values.insert(10);
        for v in &values {
            let e = r.by_mode(*v).unwrap_or_else(|| panic!("SetMenuMode({v}) is not in the registry"));
            assert!(e.in_1_0(), "SetMenuMode({v}) goes to {}, which is out", e.name);
        }
        // Calls whose argument is a variable: each is fed by constants checked above (a parameter of a helper, or a field).
        let want: BTreeSet<String> = ["back_mode", "m", "mode", "n", "next", "target"].iter().map(|s| s.to_string()).collect();
        assert!(dynamic.is_subset(&want), "a new variable mode argument: {:?}", dynamic.difference(&want).collect::<Vec<_>>());
        assert!(values.len() >= 30, "found only {} constants", values.len());
    }

    #[test]
    fn every_vanilla_menu_mode_is_registered_or_out_with_a_reason() {
        let Some(src) = pristine_main() else { return };
        let start = src.find("protected void DrawMenu(GameTime gameTime)").unwrap();
        let end = start + src[start..].find("\n\t}\n").unwrap();
        let body = &src[start..end];
        let r = ScreenRegistry::vanilla();
        let mut found = BTreeSet::new();
        let mut rest = body;
        while let Some(i) = rest.find("menuMode ") {
            rest = &rest[i + 9..];
            let Some(t) = rest.strip_prefix("== ").or_else(|| rest.strip_prefix("!= ")) else { continue };
            let n: String = t.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
            if let Ok(v) = n.parse::<i32>() {
                found.insert(v);
            }
        }
        assert_eq!(found.len(), 58, "the chain's distinct menuMode values");
        let mut out = Vec::new();
        for v in &found {
            let e = r.by_mode(*v).unwrap_or_else(|| panic!("vanilla menuMode {v} is neither registered nor listed as out"));
            if !e.in_1_0() {
                assert!(!e.out_reason.as_ref().unwrap().is_empty());
                out.push(*v);
            }
        }
        assert_eq!(out, vec![27, 889, 272727]);
        // And the registry has no mode the chain does not know.
        for e in r.entries() {
            if let ScreenKind::MenuMode(v) = e.kind {
                assert!(found.contains(&v) || v == mode::MODS, "{} ({v}) is not in vanilla's chain", e.name);
            }
        }
    }

    #[test]
    fn a_mod_registers_and_replaces_by_name() {
        let mut r = ScreenRegistry::vanilla();
        let n = r.len();
        // A new menu mode gets a number above vanilla's.
        let m = r.register_mode("mod_menu", "mod:example").unwrap();
        assert!(m >= MOD_MODE_START);
        assert_eq!(r.by_mode(m).unwrap().name, "mod_menu");
        let m2 = r.register_mode("mod_menu_2", "mod:example").unwrap();
        assert_eq!(m2, m + 1);
        // A new UIState screen.
        r.register(ScreenEntry::new("mod_screen", ScreenKind::MenuUiState, "mod:example")).unwrap();
        assert!(r.menu_ui_screen("mod_screen").is_some());
        assert_eq!(r.len(), n + 3);
        // Duplicates are refused.
        assert_eq!(r.register(ScreenEntry::new("achievements", ScreenKind::MenuUiState, "mod:x")), Err(ScreenError::DuplicateName("achievements".into())));
        assert_eq!(r.register(ScreenEntry::new("another", ScreenKind::MenuMode(0), "mod:x")), Err(ScreenError::DuplicateMode(0)));
        // Replace the module of a vanilla screen: same name, kind and position.
        let pos = r.entries().iter().position(|e| e.name == "settings").unwrap();
        assert_eq!(r.replace_mode_module("settings", "mod:settings").unwrap(), "menu_modes_f");
        assert_eq!(r.get_mode("settings").unwrap().module, "mod:settings");
        assert_eq!(r.entries().iter().position(|e| e.name == "settings").unwrap(), pos);
        // A UIState and a mode may share a name (character_select); each is replaced in its own namespace.
        assert_eq!(r.replace_module("character_select", "mod:cs").unwrap(), "character_select");
        assert_eq!(r.by_mode(mode::CHARACTER_SELECT).unwrap().module, "menu_modes_c");
        assert_eq!(r.by_mode(mode::SETTINGS).unwrap().name, "settings");
        // A mod can provide an out screen.
        assert!(!r.get("resource_packs").unwrap().in_1_0());
        r.replace_module("resource_packs", "mod:packs").unwrap();
        assert!(r.get("resource_packs").unwrap().in_1_0());
        assert_eq!(r.replace_module("nope", "x"), Err(ScreenError::Unknown("nope".into())));
        // Remove.
        assert!(r.remove("mod_screen").is_ok() && r.get("mod_screen").is_none());
        assert_eq!(r.remove("mod_screen"), Err(ScreenError::Unknown("mod_screen".into())));
        // The vanilla table is untouched by a mod's registry changes.
        assert_eq!(ScreenRegistry::vanilla().len(), n);
    }
}
