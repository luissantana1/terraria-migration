//! `TriggersSet`, `TriggersPack` and the ordered map they use (plan 71, 9a1; TriggersSet.cs 1-781, TriggersPack.cs 1-43).
//!
//! `KeyStatus` and `LatestInputMode` are C# `Dictionary`s. Their iteration order is insertion order (no removals happen
//! in vanilla), and `TriggersPack` and `TriggersSet.Reset` iterate them, so `OrderedMap` keeps insertion order.
//! Lookups of a missing key panic, as C#'s indexer throws `KeyNotFoundException`.
//!
//! The 60 named triggers (`MouseLeft` ... `ToggleCameraMode`) are accessors in `triggers_gen.rs`, generated from the C#.

use crate::enums::InputMode;
use crate::triggers_gen::KNOWN_TRIGGERS;
use std::ops::Index;

/// A string-keyed map that keeps insertion order, as C#'s `Dictionary<string, T>` enumerates in practice.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderedMap<V> {
    entries: Vec<(String, V)>,
}

impl<V> Default for OrderedMap<V> {
    fn default() -> Self {
        OrderedMap { entries: Vec::new() }
    }
}

impl<V> OrderedMap<V> {
    /// An empty map.
    pub fn new() -> Self {
        Self::default()
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when there are no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn position(&self, key: &str) -> Option<usize> {
        self.entries.iter().position(|(k, _)| k == key)
    }

    /// `ContainsKey`.
    pub fn contains_key(&self, key: &str) -> bool {
        self.position(key).is_some()
    }

    /// `TryGetValue`.
    pub fn get(&self, key: &str) -> Option<&V> {
        self.position(key).map(|i| &self.entries[i].1)
    }

    /// Mutable `TryGetValue`.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        self.position(key).map(move |i| &mut self.entries[i].1)
    }

    /// `Dictionary.Add`: adds a new entry at the end. Panics when the key exists (C# throws `ArgumentException`).
    pub fn add(&mut self, key: &str, value: V) {
        assert!(!self.contains_key(key), "duplicate key {key:?}");
        self.entries.push((key.to_string(), value));
    }

    /// The indexer set (`d[key] = value`): replaces the value in place when the key exists, else adds at the end.
    pub fn set(&mut self, key: &str, value: V) {
        match self.position(key) {
            Some(i) => self.entries[i].1 = value,
            None => self.entries.push((key.to_string(), value)),
        }
    }

    /// `Dictionary.Remove`: removes the entry and keeps the order of the others. Returns the removed value.
    pub fn remove(&mut self, key: &str) -> Option<V> {
        self.position(key).map(|i| self.entries.remove(i).1)
    }

    /// `Dictionary.Clear`.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// The keys in order (a copy, as `ToList()` in the C# loops).
    pub fn keys(&self) -> Vec<String> {
        self.entries.iter().map(|(k, _)| k.clone()).collect()
    }

    /// The entries in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// The values in order, mutable (for the loops that rewrite every value).
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.entries.iter_mut().map(|(_, v)| v)
    }
}

impl<V> Index<&str> for OrderedMap<V> {
    type Output = V;

    fn index(&self, key: &str) -> &V {
        match self.get(key) {
            Some(v) => v,
            None => panic!("KeyNotFoundException: {key:?}"),
        }
    }
}

/// `TriggersSet`: the state of every named trigger for one tick, plus the movement and hotbar bookkeeping.
#[derive(Clone, Debug, PartialEq)]
pub struct TriggersSet {
    /// `KeyStatus`: one bool per known trigger, keyed by the trigger's name.
    pub key_status: OrderedMap<bool>,
    /// `LatestInputMode`: the device mode that last set each trigger (not copied by `clone_from_set`).
    pub latest_input_mode: OrderedMap<InputMode>,
    /// `UsedMovementKey` (field initialiser `true`).
    pub used_movement_key: bool,
    /// `HotbarScrollCD`.
    pub hotbar_scroll_cd: i32,
    /// `HotbarHoldTime`.
    pub hotbar_hold_time: i32,
}

impl Default for TriggersSet {
    fn default() -> Self {
        TriggersSet {
            key_status: OrderedMap::new(),
            latest_input_mode: OrderedMap::new(),
            used_movement_key: true,
            hotbar_scroll_cd: 0,
            hotbar_hold_time: 0,
        }
    }
}

/// The game values `TriggersSet.GetNavigatorDirections` reads, passed in by the caller (9a4 and later build them from
/// `Main` and `PlayerInput`). `using_dpad_movekeys` is `PlayerInput.CurrentProfile.UsingDpadMovekeys()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavigatorContext {
    pub game_menu: bool,
    pub ingame_options_window: bool,
    pub edit_chest: bool,
    pub edit_sign: bool,
    pub player_inventory: bool,
    /// `Main.LocalPlayer.talkNPC != -1`.
    pub talking_to_npc: bool,
    pub using_dpad_movekeys: bool,
}

/// C# `bool.ToInt()`: 1 or 0.
fn to_int(b: bool) -> i32 {
    if b {
        1
    } else {
        0
    }
}

impl TriggersSet {
    /// An empty set (no keys until `setup_keys`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads `KeyStatus[key]`. Panics on an unknown key.
    pub fn key_bool(&self, key: &str) -> bool {
        self.key_status[key]
    }

    /// Writes `KeyStatus[key] = value` (adds the key when it is new).
    pub fn set_key_bool(&mut self, key: &str, value: bool) {
        self.key_status.set(key, value);
    }

    /// `Vector2 DirectionsRaw`: `(Right - Left, Down - Up)`.
    pub fn directions_raw(&self) -> (f32, f32) {
        (
            (to_int(self.right()) - to_int(self.left())) as f32,
            (to_int(self.down()) - to_int(self.up())) as f32,
        )
    }

    /// `Reset`: every `KeyStatus` value becomes false. The other fields are kept, as in vanilla.
    pub fn reset(&mut self) {
        for v in self.key_status.values_mut() {
            *v = false;
        }
    }

    /// `CloneFrom`: copies `KeyStatus` in order, clears `LatestInputMode` (it is NOT copied: vanilla's quirk), and copies
    /// `UsedMovementKey`, `HotbarScrollCD` and `HotbarHoldTime`.
    pub fn clone_from_set(&mut self, other: &TriggersSet) {
        self.key_status.clear();
        self.latest_input_mode.clear();
        for (k, v) in other.key_status.iter() {
            self.key_status.add(k, *v);
        }
        self.used_movement_key = other.used_movement_key;
        self.hotbar_scroll_cd = other.hotbar_scroll_cd;
        self.hotbar_hold_time = other.hotbar_hold_time;
    }

    /// `SetupKeys`: clears `KeyStatus` and adds every known trigger as false, in `KnownTriggers` order.
    pub fn setup_keys(&mut self) {
        self.key_status.clear();
        for name in KNOWN_TRIGGERS {
            self.key_status.add(name, false);
        }
    }

    /// `GetNavigatorDirections`: the raw directions, plus the menu keys when the menu rules allow them (the menu flag is
    /// the game menu, the options window, the chest and sign editors, or the inventory or an NPC talk with the d-pad
    /// move keys on). Returns `(Right - Left, Down - Up)` with the menu keys counted in.
    pub fn navigator_directions(&self, ctx: &NavigatorContext) -> (f32, f32) {
        let flag = ctx.game_menu
            || ctx.ingame_options_window
            || ctx.edit_chest
            || ctx.edit_sign
            || ((ctx.player_inventory || ctx.talking_to_npc) && ctx.using_dpad_movekeys);
        let up = self.up() || (flag && self.menu_up());
        let right = self.right() || (flag && self.menu_right());
        let down = self.down() || (flag && self.menu_down());
        let left = self.left() || (flag && self.menu_left());
        ((to_int(right) - to_int(left)) as f32, (to_int(down) - to_int(up)) as f32)
    }
}

/// `TriggersPack`: the current, previous, just-pressed and just-released sets of one player's input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriggersPack {
    pub current: TriggersSet,
    pub old: TriggersSet,
    pub just_pressed: TriggersSet,
    pub just_released: TriggersSet,
}

impl TriggersPack {
    /// A pack with empty sets (call `initialize` before use).
    pub fn new() -> Self {
        Self::default()
    }

    /// `Initialize`: `SetupKeys` on all four sets.
    pub fn initialize(&mut self) {
        self.current.setup_keys();
        self.old.setup_keys();
        self.just_pressed.setup_keys();
        self.just_released.setup_keys();
    }

    /// `Reset`: `Old` becomes a copy of `Current`, then `Current` is reset.
    pub fn reset(&mut self) {
        self.old.clone_from_set(&self.current);
        self.current.reset();
    }

    /// `Update`: `JustPressed` = now and not before; `JustReleased` = before and not now.
    pub fn update(&mut self) {
        compare_diffs(&mut self.just_pressed, &self.old, &self.current);
        compare_diffs(&mut self.just_released, &self.current, &self.old);
    }
}

/// `TriggersPack.CompareDiffs`: `bearer` becomes `newset && !oldset` for every key of `bearer`. Panics when a key of
/// `bearer` is missing from `oldset` or `newset`, as the C# indexers do.
pub fn compare_diffs(bearer: &mut TriggersSet, oldset: &TriggersSet, newset: &TriggersSet) {
    bearer.reset();
    for key in bearer.key_status.keys() {
        let value = newset.key_status[key.as_str()] && !oldset.key_status[key.as_str()];
        bearer.key_status.set(&key, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::triggers_gen::KNOWN_TRIGGERS;

    fn set_up() -> TriggersSet {
        let mut s = TriggersSet::new();
        s.setup_keys();
        s
    }

    #[test]
    fn setup_keys_inserts_known_triggers_in_order_all_false() {
        let s = set_up();
        let keys: Vec<&str> = s.key_status.iter().map(|(k, _)| k).collect();
        assert_eq!(keys, KNOWN_TRIGGERS.to_vec());
        assert_eq!(keys.len(), 60);
        assert!(s.key_status.iter().all(|(_, v)| !*v));
        assert!(s.used_movement_key);
    }

    #[test]
    fn accessors_read_and_write_their_key() {
        let mut s = set_up();
        s.set_mouse_left(true);
        assert!(s.mouse_left());
        assert!(s.key_bool("MouseLeft"));
        s.set_dpad_mouse_snap1(true);
        assert!(s.key_bool("DpadSnap1"));
        s.set_open_creative_powers_menu(true);
        assert!(s.key_bool("ToggleCreativeMenu"));
        assert!(s.open_creative_powers_menu());
    }

    #[test]
    #[should_panic]
    fn reading_an_unknown_key_panics_like_csharp() {
        let s = TriggersSet::new();
        let _ = s.key_bool("Jump");
    }

    #[test]
    fn reset_clears_keys_and_keeps_the_other_fields() {
        let mut s = set_up();
        s.set_jump(true);
        s.latest_input_mode.set("Jump", InputMode::Mouse);
        s.used_movement_key = false;
        s.hotbar_scroll_cd = 5;
        s.reset();
        assert!(!s.jump());
        assert_eq!(s.latest_input_mode.len(), 1);
        assert!(!s.used_movement_key);
        assert_eq!(s.hotbar_scroll_cd, 5);
    }

    #[test]
    fn clone_from_copies_keys_but_not_latest_input_mode() {
        let mut a = set_up();
        a.set_grapple(true);
        a.latest_input_mode.set("Grapple", InputMode::XBoxGamepad);
        a.used_movement_key = false;
        a.hotbar_scroll_cd = 3;
        a.hotbar_hold_time = 7;
        let mut b = TriggersSet::new();
        b.latest_input_mode.set("Jump", InputMode::Keyboard);
        b.clone_from_set(&a);
        assert_eq!(b.key_status, a.key_status);
        assert!(b.grapple());
        assert!(b.latest_input_mode.is_empty());
        assert!(!b.used_movement_key);
        assert_eq!((b.hotbar_scroll_cd, b.hotbar_hold_time), (3, 7));
    }

    #[test]
    fn directions_raw_follows_the_four_keys() {
        let mut s = set_up();
        assert_eq!(s.directions_raw(), (0.0, 0.0));
        s.set_right(true);
        s.set_up(true);
        assert_eq!(s.directions_raw(), (1.0, -1.0));
        s.set_left(true);
        s.set_right(false);
        s.set_up(false);
        s.set_down(true);
        assert_eq!(s.directions_raw(), (-1.0, 1.0));
    }

    #[test]
    fn navigator_menu_keys_count_only_under_the_menu_rules() {
        let mut s = set_up();
        s.set_menu_up(true);
        s.set_menu_right(true);
        let none = NavigatorContext::default();
        assert_eq!(s.navigator_directions(&none), (0.0, 0.0));
        let menu = NavigatorContext { game_menu: true, ..none };
        assert_eq!(s.navigator_directions(&menu), (1.0, -1.0));
        let inv_no_movekeys = NavigatorContext { player_inventory: true, ..none };
        assert_eq!(s.navigator_directions(&inv_no_movekeys), (0.0, 0.0));
        let inv_movekeys = NavigatorContext { player_inventory: true, using_dpad_movekeys: true, ..none };
        assert_eq!(s.navigator_directions(&inv_movekeys), (1.0, -1.0));
        let talk = NavigatorContext { talking_to_npc: true, using_dpad_movekeys: true, ..none };
        assert_eq!(s.navigator_directions(&talk), (1.0, -1.0));
        let chest = NavigatorContext { edit_chest: true, ..none };
        assert_eq!(s.navigator_directions(&chest), (1.0, -1.0));
    }

    #[test]
    fn navigator_raw_keys_always_count() {
        let mut s = set_up();
        s.set_left(true);
        s.set_down(true);
        assert_eq!(s.navigator_directions(&NavigatorContext::default()), (-1.0, 1.0));
    }

    #[test]
    fn pack_initialize_and_update_give_just_pressed_and_released() {
        let mut p = TriggersPack::new();
        p.initialize();
        // tick 0: Jump down
        p.reset();
        p.current.set_jump(true);
        p.update();
        assert!(p.just_pressed.jump());
        assert!(!p.just_released.jump());
        // tick 1: Jump held
        p.reset();
        p.current.set_jump(true);
        p.update();
        assert!(!p.just_pressed.jump());
        assert!(!p.just_released.jump());
        // tick 2: Jump up
        p.reset();
        p.update();
        assert!(!p.just_pressed.jump());
        assert!(p.just_released.jump());
        // tick 3: nothing
        p.reset();
        p.update();
        assert!(!p.just_released.jump());
    }

    #[test]
    fn compare_diffs_resets_the_bearer_first() {
        let mut old = set_up();
        let mut new = set_up();
        let mut bearer = set_up();
        bearer.set_jump(true);
        old.set_throw(true);
        new.set_jump(true);
        compare_diffs(&mut bearer, &old, &new);
        assert!(bearer.jump());
        assert!(!bearer.throw());
        assert_eq!(bearer.key_status.iter().filter(|(_, v)| **v).count(), 1);
    }

    #[test]
    fn ordered_map_keeps_insertion_order_and_indexer_semantics() {
        let mut m: OrderedMap<i32> = OrderedMap::new();
        m.add("b", 1);
        m.add("a", 2);
        m.set("b", 3);
        m.set("c", 4);
        let got: Vec<(&str, i32)> = m.iter().map(|(k, v)| (k, *v)).collect();
        assert_eq!(got, vec![("b", 3), ("a", 2), ("c", 4)]);
        assert_eq!(m.keys(), vec!["b", "a", "c"]);
        assert_eq!(m["a"], 2);
        assert!(m.get("zz").is_none());
    }

    #[test]
    #[should_panic]
    fn ordered_map_add_rejects_duplicates() {
        let mut m: OrderedMap<i32> = OrderedMap::new();
        m.add("a", 1);
        m.add("a", 2);
    }

    /// The C# source under `pristine/`, if this checkout has it (the 8i1 pattern: skipped when absent).
    fn pristine_gameinput(file: &str) -> Option<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../pristine/Terraria/GameInput")
            .join(file);
        std::fs::read_to_string(path).ok()
    }

    fn quoted(line: &str) -> Option<String> {
        let a = line.find('"')?;
        let b = line[a + 1..].find('"')? + a + 1;
        Some(line[a + 1..b].to_string())
    }

    #[test]
    fn trigger_list_and_names_equal_the_csharp_source() {
        let (Some(names_cs), Some(set_cs), Some(pi_cs)) = (
            pristine_gameinput("TriggerNames.cs"),
            pristine_gameinput("TriggersSet.cs"),
            pristine_gameinput("PlayerInput.cs"),
        ) else {
            eprintln!("pristine/ not present: skipped");
            return;
        };
        // TriggerNames: `public const string IDENT = "value";` in source order
        let mut cs_names: Vec<(String, String)> = Vec::new();
        for line in names_cs.lines() {
            if let Some(rest) = line.trim().strip_prefix("public const string ") {
                let ident = rest.split(' ').next().unwrap().to_string();
                cs_names.push((ident, quoted(rest).unwrap()));
            }
        }
        assert_eq!(cs_names.len(), 60);
        let gen_names: Vec<(String, String)> = crate::trigger_names::ALL
            .iter()
            .map(|(i, v)| (i.to_string(), v.to_string()))
            .collect();
        assert_eq!(gen_names, cs_names);
        // TriggersSet 1-781: the getter keys, in property order, and the property count
        let head: Vec<&str> = set_cs.lines().take(781).collect();
        let getter_keys: Vec<String> = head
            .iter()
            .filter_map(|l| l.find("return KeyStatus[\"").map(|i| quoted(&l[i + 7..]).unwrap()))
            .collect();
        let props = head.iter().filter(|l| {
            let t = l.trim();
            t.starts_with("public bool ") && !t.contains('=') && !t.ends_with(';')
        });
        assert_eq!(props.count(), 60);
        assert_eq!(getter_keys.len(), 60);
        // PlayerInput.KnownTriggers 229-237: the list in order
        let known_cs: Vec<String> = pi_cs
            .lines()
            .skip(228)
            .take(9)
            .flat_map(|l| {
                let mut out = Vec::new();
                let mut rest = l;
                while let Some(a) = rest.find('"') {
                    let b = rest[a + 1..].find('"').unwrap() + a + 1;
                    out.push(rest[a + 1..b].to_string());
                    rest = &rest[b + 1..];
                }
                out
            })
            .collect();
        assert_eq!(known_cs, KNOWN_TRIGGERS.to_vec());
        let mut sorted_getters = getter_keys.clone();
        let mut sorted_known: Vec<String> = KNOWN_TRIGGERS.iter().map(|s| s.to_string()).collect();
        sorted_getters.sort();
        sorted_known.sort();
        assert_eq!(sorted_getters, sorted_known);
    }

    #[test]
    fn known_triggers_are_all_accessors_in_the_generated_file() {
        // every accessor in triggers_gen.rs reads a key of KNOWN_TRIGGERS, and there are 60 of them
        let text = include_str!("triggers_gen.rs");
        let mut keys = Vec::new();
        for line in text.lines() {
            if let Some(i) = line.find("self.key_bool(\"") {
                let rest = &line[i + "self.key_bool(\"".len()..];
                keys.push(rest[..rest.find('"').unwrap()].to_string());
            }
        }
        assert_eq!(keys.len(), 60);
        for k in &keys {
            assert!(KNOWN_TRIGGERS.contains(&k.as_str()), "{k} is not a known trigger");
        }
    }
}
