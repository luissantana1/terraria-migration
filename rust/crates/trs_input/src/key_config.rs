//! `KeyConfiguration` (plan 71, 9a1; KeyConfiguration.cs 1-94): the binding table, trigger name to the list of key or
//! button names that press it, with the rules that turn a raw key into trigger bits.
//!
//! The key names are the XNA `Keys` and `Buttons` names (9a2 builds the tables); this module only compares strings.
//! `Main.gameMenu` and `Main.ingameOptionsWindow` are passed in as `game_menu_or_options` by the caller.

use crate::triggers::{OrderedMap, TriggersSet};
use crate::enums::InputMode;
use crate::triggers_gen::KNOWN_TRIGGERS;

/// `KeyConfiguration`: for each known trigger, the bound key names in order. `KeyStatus` is a `Dictionary<string,
/// List<string>>`, kept in insertion order (`SetupKeys` inserts the known triggers in `KnownTriggers` order).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyConfiguration {
    pub key_status: OrderedMap<Vec<String>>,
    /// Binding entries of the file whose trigger is not known (yet): kept unchanged and written back after the known ones,
    /// so a mod's binding survives a run without the mod (plan 71, Mod-readiness rule 1). Vanilla drops them on read; the
    /// difference has no gameplay effect (announced in the plan). Moved into `key_status` by [`Self::add_known_trigger`].
    pub unknown: OrderedMap<Vec<String>>,
}

impl KeyConfiguration {
    /// An empty configuration (call `setup_keys`).
    pub fn new() -> Self {
        Self::default()
    }

    /// `DoGrappleAndInteractShareTheSameKey`: both `Grapple` and `MouseRight` have bindings, and the first `MouseRight`
    /// binding is one of the `Grapple` bindings. Panics when either key is missing (as the C# indexer does).
    pub fn do_grapple_and_interact_share_the_same_key(&self) -> bool {
        let grapple = &self.key_status["Grapple"];
        let mouse_right = &self.key_status["MouseRight"];
        if !grapple.is_empty() && !mouse_right.is_empty() {
            return mouse_right.contains(&grapple[0]);
        }
        false
    }

    /// `SetupKeys`: clears the table and adds every known trigger with an empty list, in `KnownTriggers` order.
    pub fn setup_keys(&mut self) {
        self.key_status.clear();
        for name in KNOWN_TRIGGERS {
            self.key_status.add(name, Vec::new());
        }
    }

    /// `Processkey`: every trigger bound to `new_key` is set on `set` with `mode` as its latest mode. Then
    /// `UsedMovementKey` becomes true when a movement or hotbar-plus/minus trigger is down, or a menu direction is down
    /// while the game menu or the options window is open (`game_menu_or_options`).
    pub fn process_key(&self, set: &mut TriggersSet, new_key: &str, mode: InputMode, game_menu_or_options: bool) {
        for (name, keys) in self.key_status.iter() {
            if keys.iter().any(|k| k == new_key) {
                set.key_status.set(name, true);
                set.latest_input_mode.set(name, mode);
            }
        }
        if set.up()
            || set.down()
            || set.left()
            || set.right()
            || set.hotbar_plus()
            || set.hotbar_minus()
            || (game_menu_or_options && (set.menu_up() || set.menu_down() || set.menu_left() || set.menu_right()))
        {
            set.used_movement_key = true;
        }
    }

    /// `CopyKeyState`: for every trigger bound to `new_key`, `new_set` takes `old_set`'s value of that trigger.
    pub fn copy_key_state(&self, old_set: &TriggersSet, new_set: &mut TriggersSet, new_key: &str) {
        for (name, keys) in self.key_status.iter() {
            if keys.iter().any(|k| k == new_key) {
                let value = old_set.key_status[name];
                new_set.key_status.set(name, value);
            }
        }
    }

    /// Adds a trigger that is not in the vanilla table (a mod's trigger, `mod_registry`): its binding is the one the file
    /// kept in `unknown` when there is one, else `defaults`. Does nothing when the trigger is already in the table.
    pub fn add_known_trigger(&mut self, name: &str, defaults: Vec<String>) {
        if self.key_status.contains_key(name) {
            return;
        }
        let keys = self.unknown.remove(name).unwrap_or(defaults);
        self.key_status.add(name, keys);
    }

    /// `ReadPreferences`: for each entry of `dict` whose trigger is known, replaces that trigger's keys with the entry's
    /// keys (in order). Unknown trigger names are kept in `unknown` (see the field; vanilla ignores them).
    pub fn read_preferences(&mut self, dict: &OrderedMap<Vec<String>>) {
        for (name, keys) in dict.iter() {
            if !self.key_status.contains_key(name) {
                self.unknown.set(name, keys.clone());
                continue;
            }
            let target = self.key_status.get_mut(name).expect("checked above");
            target.clear();
            target.extend(keys.iter().cloned());
        }
    }

    /// `WritePreferences`: every trigger with at least one key, in table order; then `MouseLeft` defaults to `Mouse1` and
    /// `Inventory` to `Escape` when they are missing or empty (added at the end, as C#'s indexer does).
    pub fn write_preferences(&self) -> OrderedMap<Vec<String>> {
        let mut dict: OrderedMap<Vec<String>> = OrderedMap::new();
        for (name, keys) in self.key_status.iter() {
            if !keys.is_empty() {
                dict.add(name, keys.clone());
            }
        }
        if !dict.contains_key("MouseLeft") || dict["MouseLeft"].is_empty() {
            dict.set("MouseLeft", vec!["Mouse1".to_string()]);
        }
        if !dict.contains_key("Inventory") || dict["Inventory"].is_empty() {
            dict.set("Inventory", vec!["Escape".to_string()]);
        }
        // Unknown (mod) entries last; none when every trigger of the file is in the table, so vanilla files are unchanged.
        for (name, keys) in self.unknown.iter() {
            if !self.key_status.contains_key(name) && !keys.is_empty() {
                dict.set(name, keys.clone());
            }
        }
        dict
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(kc: &mut KeyConfiguration, name: &str, keys: &[&str]) {
        let v: Vec<String> = keys.iter().map(|s| s.to_string()).collect();
        kc.key_status.set(name, v);
    }

    fn fresh() -> (KeyConfiguration, TriggersSet) {
        let mut kc = KeyConfiguration::new();
        kc.setup_keys();
        let mut s = TriggersSet::new();
        s.setup_keys();
        (kc, s)
    }

    #[test]
    fn setup_keys_adds_every_known_trigger_empty() {
        let (kc, _) = fresh();
        let names: Vec<&str> = kc.key_status.iter().map(|(k, _)| k).collect();
        assert_eq!(names, KNOWN_TRIGGERS.to_vec());
        assert!(kc.key_status.iter().all(|(_, v)| v.is_empty()));
    }

    #[test]
    fn process_key_sets_bound_triggers_and_mode() {
        let (mut kc, mut s) = fresh();
        bind(&mut kc, "Jump", &["Space", "W"]);
        bind(&mut kc, "Up", &["W"]);
        kc.process_key(&mut s, "W", InputMode::Keyboard, false);
        assert!(s.jump());
        assert!(s.up());
        assert_eq!(s.latest_input_mode.get("Jump"), Some(&InputMode::Keyboard));
        assert_eq!(s.latest_input_mode.get("Up"), Some(&InputMode::Keyboard));
        assert!(s.used_movement_key);
        assert!(!s.grapple());
    }

    #[test]
    fn process_key_unbound_key_does_nothing() {
        let (mut kc, mut s) = fresh();
        bind(&mut kc, "Jump", &["Space"]);
        s.used_movement_key = false;
        kc.process_key(&mut s, "Q", InputMode::Mouse, false);
        assert!(!s.jump());
        assert!(s.latest_input_mode.is_empty());
        assert!(!s.used_movement_key);
    }

    #[test]
    fn process_key_menu_direction_counts_as_movement_only_in_menus() {
        let (mut kc, mut s) = fresh();
        bind(&mut kc, "MenuUp", &["Up"]);
        s.used_movement_key = false;
        kc.process_key(&mut s, "Up", InputMode::Keyboard, false);
        assert!(!s.used_movement_key);
        let mut s2 = { let mut t = TriggersSet::new(); t.setup_keys(); t };
        kc.process_key(&mut s2, "Up", InputMode::Keyboard, true);
        assert!(s2.used_movement_key);
    }

    #[test]
    fn process_key_hotbar_plus_counts_as_movement() {
        let (mut kc, mut s) = fresh();
        bind(&mut kc, "HotbarPlus", &["OemPlus"]);
        s.used_movement_key = false;
        kc.process_key(&mut s, "OemPlus", InputMode::Keyboard, false);
        assert!(s.hotbar_plus());
        assert!(s.used_movement_key);
    }

    #[test]
    fn copy_key_state_copies_only_bound_triggers() {
        let (mut kc, mut old) = fresh();
        let (_, mut new) = fresh();
        bind(&mut kc, "Jump", &["Space"]);
        bind(&mut kc, "Throw", &["Space", "F"]);
        old.set_jump(true);
        old.set_throw(true);
        old.set_grapple(true);
        kc.copy_key_state(&old, &mut new, "Space");
        assert!(new.jump());
        assert!(new.throw());
        assert!(!new.grapple());
        kc.copy_key_state(&old, &mut new, "Z");
        assert!(new.throw() && new.jump());
    }

    #[test]
    fn grapple_and_interact_share_a_key_when_mouse_right_first_is_grapple_first() {
        let (mut kc, _) = fresh();
        assert!(!kc.do_grapple_and_interact_share_the_same_key());
        bind(&mut kc, "Grapple", &["Mouse2"]);
        bind(&mut kc, "MouseRight", &["Mouse2", "Mouse3"]);
        assert!(kc.do_grapple_and_interact_share_the_same_key());
        bind(&mut kc, "MouseRight", &["Mouse3"]);
        assert!(!kc.do_grapple_and_interact_share_the_same_key());
    }

    #[test]
    fn grapple_check_uses_only_the_first_grapple_key() {
        let (mut kc, _) = fresh();
        bind(&mut kc, "Grapple", &["Mouse3", "Mouse2"]);
        bind(&mut kc, "MouseRight", &["Mouse2"]);
        assert!(!kc.do_grapple_and_interact_share_the_same_key());
    }

    #[test]
    fn read_preferences_replaces_known_entries_and_keeps_unknown_apart() {
        let (mut kc, _) = fresh();
        bind(&mut kc, "Jump", &["Space"]);
        let mut dict: OrderedMap<Vec<String>> = OrderedMap::new();
        dict.add("Jump", vec!["Q".into(), "E".into()]);
        dict.add("Nope", vec!["X".into()]);
        kc.read_preferences(&dict);
        assert_eq!(kc.key_status["Jump"], vec!["Q".to_string(), "E".to_string()]);
        assert!(!kc.key_status.contains_key("Nope"), "an unknown name is not a trigger");
        assert_eq!(kc.unknown["Nope"], vec!["X".to_string()], "it is kept for a mod that adds it later");
    }

    #[test]
    fn add_known_trigger_takes_the_kept_binding_or_the_default() {
        let (mut kc, _) = fresh();
        let mut dict: OrderedMap<Vec<String>> = OrderedMap::new();
        dict.add("Mod:Dash", vec!["G".into()]);
        kc.read_preferences(&dict);
        kc.add_known_trigger("Mod:Dash", vec!["H".into()]);
        assert_eq!(kc.key_status["Mod:Dash"], vec!["G".to_string()]);
        assert!(kc.unknown.is_empty(), "moved, not copied");
        kc.add_known_trigger("Mod:Other", vec!["H".into()]);
        assert_eq!(kc.key_status["Mod:Other"], vec!["H".to_string()]);
        kc.add_known_trigger("Mod:Other", vec!["Z".into()]);
        assert_eq!(kc.key_status["Mod:Other"], vec!["H".to_string()], "a known trigger is not added twice");
    }

    #[test]
    fn write_preferences_skips_empty_and_adds_defaults_at_the_end() {
        let (mut kc, _) = fresh();
        bind(&mut kc, "Jump", &["Space"]);
        bind(&mut kc, "Up", &["W"]);
        let out = kc.write_preferences();
        let keys: Vec<&str> = out.iter().map(|(k, _)| k).collect();
        // table order is KnownTriggers order (Up before Jump); the defaults are added last, MouseLeft then Inventory
        assert_eq!(keys, vec!["Up", "Jump", "MouseLeft", "Inventory"]);
        assert_eq!(out["MouseLeft"], vec!["Mouse1".to_string()]);
        assert_eq!(out["Inventory"], vec!["Escape".to_string()]);
    }

    #[test]
    fn write_preferences_keeps_bound_defaults_and_their_position() {
        let (mut kc, _) = fresh();
        bind(&mut kc, "Inventory", &["Tab"]);
        bind(&mut kc, "MouseLeft", &["Mouse4"]);
        let out = kc.write_preferences();
        let keys: Vec<&str> = out.iter().map(|(k, _)| k).collect();
        assert_eq!(keys, vec!["MouseLeft", "Inventory"]);
        assert_eq!(out["Inventory"], vec!["Tab".to_string()]);
    }

    #[test]
    fn write_then_read_round_trips_the_bound_keys() {
        let (mut kc, _) = fresh();
        bind(&mut kc, "Jump", &["Space", "W"]);
        bind(&mut kc, "Grapple", &["E"]);
        let written = kc.write_preferences();
        let (mut other, _) = fresh();
        other.read_preferences(&written);
        assert_eq!(other.key_status["Jump"], kc.key_status["Jump"]);
        assert_eq!(other.key_status["Grapple"], kc.key_status["Grapple"]);
    }
}
