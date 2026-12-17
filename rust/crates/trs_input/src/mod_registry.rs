//! Mod hooks of the input layer (plan 71, "Mod-readiness": rule 1 triggers and bindings by name, rule 4 pages as a
//! registry; ids from 10,000 as the plan says). Nothing here changes a vanilla entry: a mod adds names and pages, and the
//! vanilla table, presets and link pages stay as they are when no mod is registered.
//!
//! - **Triggers.** `ModRegistry::add_trigger` adds a named trigger. Its name must be `<namespace>:<name>` (both parts
//!   non-empty), so it can never equal a vanilla name, and it must not be registered twice. Each trigger has a default
//!   binding per stored input mode. `extend_set` adds it to a `TriggersSet` (false), `extend_profile` and
//!   `extend_profiles` add it to the key configurations of the profiles and the presets (the binding of a file that
//!   has it wins over the default; see `KeyConfiguration::add_known_trigger`).
//! - **Profile file.** A binding whose name is not known is kept by `KeyConfiguration` and written back unchanged
//!   (`unknown`), so a file saved with a mod still loads without it, and the same bytes come back with the mod present.
//! - **Pages.** `register_mod_page` is the public facade over `UiLinkNavigator::register_page` for a mod page. Its id must
//!   be at least `MOD_PAGE_ID_MIN` (10,000, and above the vanilla maximum `page::ALL`), and its point ids must be above
//!   every vanilla point (`vanilla_point_max`), so no vanilla point is replaced. The loader that hands out the ids is
//!   step 14's; until then a mod's ids are its own (the plan's note).
//!
//! Tests: a mod adds a trigger, a binding and a page without touching the vanilla ones; the vanilla list stays 60 names;
//! the profile file round trip is byte-equal with and without the mod trigger.

use crate::enums::InputMode;
use crate::gamepad_ids_gen::{page, point};
use crate::key_config::KeyConfiguration;
use crate::link_navigator::UiLinkNavigator;
use crate::player_input_profiles::InputProfiles;
use crate::profile::PlayerInputProfile;
use crate::triggers::TriggersSet;
use crate::triggers_gen::KNOWN_TRIGGERS;
use crate::ui_link::UILinkPage;

/// The lowest page id a mod may register (plan 71, "ids from 10,000").
pub const MOD_PAGE_ID_MIN: i32 = 10_000;

/// The modes whose key configuration a profile stores (`PlayerInputProfile.Save`); `Mouse` has none.
pub const STORED_MODES: [InputMode; 4] = [InputMode::Keyboard, InputMode::KeyboardUI, InputMode::XBoxGamepad, InputMode::XBoxGamepadUI];

/// The largest vanilla page id (`GamepadPageID`, 1005 `CREATIVE_MENU`).
pub fn vanilla_page_max() -> i32 {
    page::ALL.iter().map(|(_, v)| *v).max().unwrap_or(0)
}

/// The largest vanilla point id (`GamepadPointID`).
pub fn vanilla_point_max() -> i32 {
    point::ALL.iter().map(|(_, v)| *v).max().unwrap_or(0)
}

/// A rejected registration. The registry changes nothing when it returns one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModError {
    /// The name has no `<namespace>:` prefix, or an empty part.
    BadName(String),
    /// The name is a vanilla trigger (`KNOWN_TRIGGERS`).
    VanillaName(String),
    /// The name is already registered by a mod.
    DuplicateName(String),
    /// A default binding names a mode that a profile does not store.
    UnstoredMode(InputMode),
    /// The page id is below `MOD_PAGE_ID_MIN` or not above the vanilla page maximum.
    PageIdTooLow(i32),
    /// The page id is already registered.
    PageIdTaken(i32),
    /// A point id is not above the vanilla point maximum.
    PointIdNotNew(i32),
    /// A point id is already registered (by a vanilla page or another mod page).
    PointIdTaken(i32),
}

/// One mod trigger: its name and its default binding per stored input mode (empty when a mode has none).
#[derive(Clone, Debug, PartialEq)]
pub struct ModTrigger {
    pub name: String,
    pub defaults: Vec<(InputMode, Vec<String>)>,
}

/// The mod triggers, in registration order (after the vanilla 60 in every table).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModRegistry {
    triggers: Vec<ModTrigger>,
}

impl ModRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `name` (`<namespace>:<name>`) with its default bindings. Returns an error and changes nothing otherwise.
    pub fn add_trigger(&mut self, name: &str, defaults: Vec<(InputMode, Vec<String>)>) -> Result<(), ModError> {
        match name.split_once(':') {
            Some((ns, part)) if !ns.is_empty() && !part.is_empty() && !part.contains(':') => {}
            _ => return Err(ModError::BadName(name.to_string())),
        }
        if KNOWN_TRIGGERS.contains(&name) {
            return Err(ModError::VanillaName(name.to_string()));
        }
        if self.triggers.iter().any(|t| t.name == name) {
            return Err(ModError::DuplicateName(name.to_string()));
        }
        if let Some((mode, _)) = defaults.iter().find(|(m, _)| !STORED_MODES.contains(m)) {
            return Err(ModError::UnstoredMode(*mode));
        }
        self.triggers.push(ModTrigger { name: name.to_string(), defaults });
        Ok(())
    }

    /// The registered mod triggers, in order.
    pub fn triggers(&self) -> &[ModTrigger] {
        &self.triggers
    }

    /// The default binding of `name` for `mode` (empty when the trigger or the mode has none).
    pub fn default_keys(&self, name: &str, mode: InputMode) -> Vec<String> {
        self.triggers
            .iter()
            .find(|t| t.name == name)
            .and_then(|t| t.defaults.iter().find(|(m, _)| *m == mode))
            .map(|(_, keys)| keys.clone())
            .unwrap_or_default()
    }

    /// `SetupKeys` after the vanilla table: adds every mod trigger as false when the set does not have it yet.
    pub fn extend_set(&self, set: &mut TriggersSet) {
        for t in &self.triggers {
            if !set.key_status.contains_key(&t.name) {
                set.key_status.add(&t.name, false);
            }
        }
    }

    /// Adds every mod trigger to one profile's key configurations (the four stored modes).
    pub fn extend_profile(&self, profile: &mut PlayerInputProfile) {
        for mode in STORED_MODES {
            let kc: &mut KeyConfiguration = profile.mode_mut(mode);
            for t in &self.triggers {
                kc.add_known_trigger(&t.name, self.default_keys(&t.name, mode));
            }
        }
    }

    /// Adds every mod trigger to the profiles in use and to the four presets (`OriginalProfiles`). Call it after
    /// `InputProfiles::initialize` (which loads the file) and again after any re-initialisation.
    pub fn extend_profiles(&self, profiles: &mut InputProfiles) {
        for p in profiles.profiles.values_mut().chain(profiles.original_profiles.values_mut()) {
            self.extend_profile(p);
        }
    }
}

/// Registers a mod page through `UiLinkNavigator::register_page` after checking the id rules (see the module comment).
/// Returns an error and changes nothing when a rule fails.
pub fn register_mod_page(nav: &mut UiLinkNavigator, page: UILinkPage, id: i32, automated_default: bool) -> Result<(), ModError> {
    if id < MOD_PAGE_ID_MIN || id <= vanilla_page_max() {
        return Err(ModError::PageIdTooLow(id));
    }
    if nav.page(id).is_some() {
        return Err(ModError::PageIdTaken(id));
    }
    for (key, _) in page.link_map.iter() {
        if key <= vanilla_point_max() {
            return Err(ModError::PointIdNotNew(key));
        }
        if nav.point_page(key).is_some() {
            return Err(ModError::PointIdTaken(key));
        }
    }
    nav.register_page(page, id, automated_default);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::triggers::OrderedMap;
    use crate::ui_link::UILinkPoint;
    use std::fs;

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// A mod with one trigger: `Mod:Dash`, bound to G on the keyboard and to the X button on the gamepad.
    fn dash_mod() -> ModRegistry {
        let mut r = ModRegistry::new();
        r.add_trigger("Mod:Dash", vec![(InputMode::Keyboard, keys(&["G"])), (InputMode::XBoxGamepad, keys(&["X"]))]).unwrap();
        r
    }

    /// A fresh temp folder.
    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("trs_input_mod_{}_{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn add_trigger_checks_the_name_and_the_modes() {
        let mut r = ModRegistry::new();
        assert_eq!(r.add_trigger("Dash", vec![]), Err(ModError::BadName("Dash".into())));
        assert_eq!(r.add_trigger(":Dash", vec![]), Err(ModError::BadName(":Dash".into())));
        assert_eq!(r.add_trigger("Mod:", vec![]), Err(ModError::BadName("Mod:".into())));
        assert_eq!(r.add_trigger("Mod:A:B", vec![]), Err(ModError::BadName("Mod:A:B".into())));
        assert_eq!(r.add_trigger("Jump", vec![]), Err(ModError::BadName("Jump".into())), "a vanilla name has no namespace");
        assert_eq!(r.add_trigger("Mouse:Left", vec![]), Ok(()));
        assert_eq!(r.add_trigger("Mouse:Left", vec![]), Err(ModError::DuplicateName("Mouse:Left".into())));
        assert_eq!(
            r.add_trigger("Mod:Mouse", vec![(InputMode::Mouse, keys(&["Mouse1"]))]),
            Err(ModError::UnstoredMode(InputMode::Mouse)),
            "the Mouse mode has no key configuration"
        );
        assert_eq!(r.triggers().len(), 1, "a rejected trigger changes nothing");
    }

    #[test]
    fn a_mod_trigger_is_added_after_the_sixty_vanilla_names_and_the_vanilla_list_is_unchanged() {
        let r = dash_mod();
        let mut set = TriggersSet::new();
        set.setup_keys();
        r.extend_set(&mut set);
        r.extend_set(&mut set);
        let names = set.key_status.keys();
        assert_eq!(names.len(), 61, "the mod adds one name, once");
        assert_eq!(names[..60], KNOWN_TRIGGERS.map(|s| s.to_string())[..], "the vanilla names and their order");
        assert_eq!(names[60], "Mod:Dash");
        assert!(!set.key_status["Mod:Dash"], "a new trigger starts released");
        assert_eq!(KNOWN_TRIGGERS.len(), 60);
    }

    #[test]
    fn a_mod_binding_is_added_per_mode_and_a_vanilla_binding_is_not_touched() {
        let r = dash_mod();
        let mut profile = PlayerInputProfile::new("Custom");
        profile.mode_mut(InputMode::Keyboard).key_status.set("Jump", keys(&["Space"]));
        r.extend_profile(&mut profile);
        assert_eq!(profile.mode(InputMode::Keyboard).key_status["Mod:Dash"], keys(&["G"]));
        assert_eq!(profile.mode(InputMode::XBoxGamepad).key_status["Mod:Dash"], keys(&["X"]));
        assert_eq!(profile.mode(InputMode::KeyboardUI).key_status["Mod:Dash"], Vec::<String>::new());
        assert_eq!(profile.mode(InputMode::Keyboard).key_status["Jump"], keys(&["Space"]), "vanilla binding unchanged");
        assert!(profile.mode(InputMode::Keyboard).key_status.get("Up").is_none(), "a bare profile gets no vanilla name from the mod");
    }

    #[test]
    fn the_profile_file_round_trips_byte_for_byte_with_and_without_the_mod() {
        // A: the vanilla file (no mod). B: the file a run with the mod writes. The vanilla part of B is A's.
        let dir_a = temp_dir("a");
        let mut a = InputProfiles::new();
        a.initialize(&dir_a);
        assert!(a.save());
        let text_a = fs::read_to_string(dir_a.join(crate::player_input_profiles::PROFILE_FILE_NAME)).unwrap();
        assert!(!text_a.contains("Mod:"), "the vanilla file holds no mod name");

        let r = dash_mod();
        let dir_b = temp_dir("b");
        fs::write(dir_b.join(crate::player_input_profiles::PROFILE_FILE_NAME), &text_a).unwrap();
        let mut b = InputProfiles::new();
        b.initialize(&dir_b);
        b.load();
        r.extend_profiles(&mut b);
        assert!(b.save());
        let text_b = fs::read_to_string(dir_b.join(crate::player_input_profiles::PROFILE_FILE_NAME)).unwrap();
        assert!(text_b.contains("\"Mod:Dash\""), "the mod binding is saved under its name");
        assert_ne!(text_a, text_b);

        // With the mod: load then save returns the same bytes.
        let dir_c = temp_dir("c");
        fs::write(dir_c.join(crate::player_input_profiles::PROFILE_FILE_NAME), &text_b).unwrap();
        let mut c = InputProfiles::new();
        c.initialize(&dir_c);
        c.load();
        r.extend_profiles(&mut c);
        assert!(c.save());
        assert_eq!(fs::read_to_string(dir_c.join(crate::player_input_profiles::PROFILE_FILE_NAME)).unwrap(), text_b);

        // Without the mod: the file B loads, the mod's entry is kept, and the same bytes are written back.
        let dir_d = temp_dir("d");
        fs::write(dir_d.join(crate::player_input_profiles::PROFILE_FILE_NAME), &text_b).unwrap();
        let mut d = InputProfiles::new();
        d.initialize(&dir_d);
        d.load();
        assert!(d.save());
        assert_eq!(fs::read_to_string(dir_d.join(crate::player_input_profiles::PROFILE_FILE_NAME)).unwrap(), text_b, "kept without the mod");

        // Without the mod, a vanilla file is unchanged (load then save).
        let dir_e = temp_dir("e");
        fs::write(dir_e.join(crate::player_input_profiles::PROFILE_FILE_NAME), &text_a).unwrap();
        let mut e = InputProfiles::new();
        e.initialize(&dir_e);
        e.load();
        assert!(e.save());
        assert_eq!(fs::read_to_string(dir_e.join(crate::player_input_profiles::PROFILE_FILE_NAME)).unwrap(), text_a);

        // The vanilla bindings of B are A's: a read of B with the mod removes nothing else.
        let p = |b: &InputProfiles| b.profiles["Custom"].mode(InputMode::Keyboard).key_status.clone();
        let mut without: OrderedMap<Vec<String>> = p(&a);
        without.remove("Mod:Dash");
        let mut with_b = p(&b);
        with_b.remove("Mod:Dash");
        assert_eq!(with_b, without, "the vanilla keyboard bindings of the Custom profile are unchanged");

        for d in [&dir_a, &dir_b, &dir_c, &dir_d, &dir_e] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_mod_page_registers_and_the_vanilla_pages_do_not_change() {
        let mut nav = UiLinkNavigator::new();
        let mut vanilla = UILinkPage::with_id(0);
        vanilla.link_map.add(100, UILinkPoint::new(100, true, -3, -4, -1, -2));
        nav.register_page(vanilla, 1000, true);
        let snapshot = |nav: &UiLinkNavigator| {
            let p = nav.page(1000).unwrap();
            (p.default_point, p.page_on_left, p.page_on_right, nav.point(100).unwrap().position, nav.point_page(100))
        };
        let before = snapshot(&nav);

        let mut mine = UILinkPage::with_id(0);
        mine.link_map.add(30_001, UILinkPoint::new(30_001, true, -3, -4, -1, -2));
        register_mod_page(&mut nav, mine, MOD_PAGE_ID_MIN, true).unwrap();

        assert_eq!(nav.page(MOD_PAGE_ID_MIN).unwrap().default_point, 30_001);
        assert_eq!(nav.point_page(30_001), Some(MOD_PAGE_ID_MIN));
        assert_eq!(snapshot(&nav), before, "the vanilla page and point are unchanged");
    }

    #[test]
    fn a_mod_page_follows_the_id_rules() {
        let mut nav = UiLinkNavigator::new();
        nav.register_page(UILinkPage::with_id(0), 1000, false);
        let page_with = |point_id: i32| {
            let mut p = UILinkPage::with_id(0);
            p.link_map.add(point_id, UILinkPoint::new(point_id, true, -3, -4, -1, -2));
            p
        };
        assert_eq!(register_mod_page(&mut nav, page_with(30_001), 9_999, true), Err(ModError::PageIdTooLow(9_999)));
        assert_eq!(register_mod_page(&mut nav, page_with(30_001), 1000, true), Err(ModError::PageIdTooLow(1000)));
        assert_eq!(register_mod_page(&mut nav, page_with(30_001), 10_000, true), Ok(()));
        assert_eq!(register_mod_page(&mut nav, page_with(30_002), 10_000, true), Err(ModError::PageIdTaken(10_000)));
        let vanilla_point = vanilla_point_max();
        assert_eq!(register_mod_page(&mut nav, page_with(vanilla_point), 10_001, true), Err(ModError::PointIdNotNew(vanilla_point)));
        assert_eq!(register_mod_page(&mut nav, page_with(30_001), 10_002, true), Err(ModError::PointIdTaken(30_001)));
        assert!(nav.page(10_001).is_none() && nav.page(10_002).is_none(), "a rejected page is not registered");
    }

    #[test]
    fn vanilla_maxima_are_the_known_tables() {
        assert_eq!(vanilla_page_max(), 1005);
        assert!(vanilla_point_max() < 30_000, "the mod point ids in these tests are above the vanilla points");
        assert!(vanilla_page_max() < MOD_PAGE_ID_MIN);
    }
}
