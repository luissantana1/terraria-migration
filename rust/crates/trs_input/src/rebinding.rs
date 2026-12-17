//! `PlayerInput`'s rebinding (PlayerInput.cs 1546-1693; plan 71, sub-step 9d1): the derped-bind fix, the conflict rule, the
//! reset of one bind to the source profile, and the capture branches of `CheckRebindingProcessKeyboard` and
//! `CheckRebindingProcessGamepad`. Vanilla's `DebugKeys` is empty and is not ported. The controls screen's out events are
//! turned into profile writes in `controls_glue`.
//!
//! Capture: while a bind is being listened for (`ListenFor`), the next key or button processed becomes the bind. A key that is
//! already in the bind's list is removed from it instead (a second press un-binds it). Escape is captured like any other key:
//! vanilla has no separate cancel for the capture (the controls screen only changes the listened bind).
//!
//! The profile is passed as `&mut` because the capture writes it in the middle of the tick: the callers in `input_update`
//! return straight after the capture, as C# does.

use crate::enums::InputMode;
use crate::input_state::{InputEffect, InputEnv, InputState};
use crate::profile::PlayerInputProfile;
use crate::triggers::OrderedMap;

/// The values `ResetKeyBinding` reads from `PlayerInput`: `OriginalProfiles` and `_selectedProfile` (`None` is C# null).
#[derive(Clone, Copy, Debug)]
pub struct RebindRefs<'a> {
    pub originals: &'a OrderedMap<PlayerInputProfile>,
    pub selected: Option<&'a str>,
}

/// The fallback source of `ResetKeyBinding` when the selected profile is not one of the originals (PlayerInput.cs 1589).
pub const RESET_SOURCE_PROFILE: &str = "Redigit's Pick";

/// The binds `FixDerpedRebinds` checks (PlayerInput.cs 1552).
pub const DERPED_REBIND_TRIGGERS: [&str; 3] = ["MouseLeft", "MouseRight", "Inventory"];

/// The modes `FixDerpedRebinds` visits: every mode but Mouse (PlayerInput.cs 1555-1558), in the enum's order.
const FIX_MODES: [InputMode; 4] = [InputMode::Keyboard, InputMode::KeyboardUI, InputMode::XBoxGamepad, InputMode::XBoxGamepadUI];

fn keys<'p>(profile: &'p PlayerInputProfile, mode: InputMode, trigger: &str) -> &'p Vec<String> {
    profile.mode(mode).key_status.get(trigger).unwrap_or_else(|| panic!("KeyStatus has no {trigger:?}"))
}

fn keys_mut<'p>(profile: &'p mut PlayerInputProfile, mode: InputMode, trigger: &str) -> &'p mut Vec<String> {
    profile.mode_mut(mode).key_status.get_mut(trigger).unwrap_or_else(|| panic!("KeyStatus has no {trigger:?}"))
}

/// `List.Remove(item)`: the first occurrence only, nothing when it is absent.
fn remove_first(list: &mut Vec<String>, item: &str) {
    if let Some(position) = list.iter().position(|x| x == item) {
        list.remove(position);
    }
}

/// `FixKeysConflict(inputMode, triggers)` (PlayerInput.cs 1570-1585): for each pair of binds,
/// every key they share is removed from both. The shared keys are the distinct items of the first list that the second holds,
/// in the first list's order (`Intersect(...).ToList()`, computed once per pair).
pub fn fix_keys_conflict(profile: &mut PlayerInputProfile, mode: InputMode, triggers: &[&str]) {
    for i in 0..triggers.len() {
        for j in (i + 1)..triggers.len() {
            let mut common: Vec<String> = Vec::new();
            for item in keys(profile, mode, triggers[i]) {
                if keys(profile, mode, triggers[j]).contains(item) && !common.contains(item) {
                    common.push(item.clone());
                }
            }
            for item in &common {
                remove_first(keys_mut(profile, mode, triggers[i]), item);
                remove_first(keys_mut(profile, mode, triggers[j]), item);
            }
        }
    }
}

/// `ResetKeyBinding(inputMode, trigger)` (PlayerInput.cs 1587-1596): the bind's list becomes the list of the source profile
/// (the selected profile when it is an original, else "Redigit's Pick").
pub fn reset_key_binding(profile: &mut PlayerInputProfile, refs: RebindRefs<'_>, mode: InputMode, trigger: &str) {
    let key = match refs.selected {
        Some(name) if refs.originals.contains_key(name) => name,
        _ => RESET_SOURCE_PROFILE,
    };
    let source_profile = refs.originals.get(key).unwrap_or_else(|| panic!("OriginalProfiles has no {key:?}"));
    let source: Vec<String> = keys(source_profile, mode, trigger).clone();
    let list = keys_mut(profile, mode, trigger);
    list.clear();
    list.extend(source);
}

/// `FixDerpedRebinds()` (PlayerInput.cs 1550-1568): in each mode but Mouse, the conflicts of the three binds are fixed, then
/// every one of the three with no key is reset.
pub fn fix_derped_rebinds(profile: &mut PlayerInputProfile, refs: RebindRefs<'_>) {
    for mode in FIX_MODES {
        fix_keys_conflict(profile, mode, &DERPED_REBIND_TRIGGERS);
        for item in DERPED_REBIND_TRIGGERS {
            if keys(profile, mode, item).len() < 1 {
                reset_key_binding(profile, refs, mode, item);
            }
        }
    }
}

/// The capture write: a key already in the list is removed from it; any other key replaces the list (PlayerInput.cs 1610-1616
/// and 1655-1661: `Contains`, `Remove`, else `KeyStatus[trigger] = new List { newKey }`).
fn capture(profile: &mut PlayerInputProfile, mode: InputMode, trigger: &str, new_key: &str) {
    let list = keys_mut(profile, mode, trigger);
    if list.iter().any(|x| x == new_key) {
        remove_first(list, new_key);
    } else {
        *list = vec![new_key.to_string()];
    }
}

impl InputState {
    /// The shared part of both capture branches: the lock is set to 3, the navigator's point is remembered, the sound 12 plays,
    /// the key is written, and `ListenFor(null, mode)` ends the listen.
    fn capture_bind(&mut self, profile: &mut PlayerInputProfile, env: &mut InputEnv, mode: InputMode, new_key: &str) {
        let trigger = self.listening_trigger.clone().expect("a bind is being listened for");
        self.navigator_rebinding_lock = 3;
        self.memo_of_last_point = env.ui_link_current_point;
        env.effects.push(InputEffect::PlaySound(12));
        capture(profile, mode, &trigger, new_key);
        self.listen_for(None, mode);
    }

    /// The end of both checks (PlayerInput.cs 1635-1638 and 1686-1689): `FixDerpedRebinds`, then `OnBindingChange`.
    fn finish_rebinding(&mut self, profile: &mut PlayerInputProfile, refs: RebindRefs<'_>, env: &mut InputEnv) -> bool {
        fix_derped_rebinds(profile, refs);
        self.profile_changed = true;
        env.effects.push(InputEffect::BindingChange);
        self.navigator_rebinding_lock > 0
    }

    /// `CheckRebindingProcessKeyboard(newKey)` (PlayerInput.cs 1643-1691). Without a rebinding in progress it only clears
    /// `_canReleaseRebindingLock` and returns whether the navigator lock is on. With one, a keyboard listen (Keyboard or
    /// KeyboardUI) captures `new_key` and sets `Main.blockKey` to it; any other listen only runs the fix and the binding
    /// change (as vanilla does, the keyboard key is then processed as usual when the lock is off). Returns the lock.
    pub(crate) fn check_rebinding_process_keyboard(
        &mut self,
        profile: &mut PlayerInputProfile,
        refs: RebindRefs<'_>,
        env: &mut InputEnv,
        new_key: &str,
    ) -> bool {
        self.can_release_rebinding_lock = false;
        if !self.currently_rebinding() {
            return self.navigator_rebinding_lock > 0;
        }
        let mode = self.listening_input_mode;
        if mode == InputMode::Keyboard || mode == InputMode::KeyboardUI {
            self.capture_bind(profile, env, mode, new_key);
            // Main.blockKey = newKey (the next processing of that key is skipped); Main.blockInput = false is the chat's
            // flag, not ported. Main.ChromaPainter.CollectBoundKeys is chroma, not ported.
            env.block_key = new_key.to_string();
        }
        self.finish_rebinding(profile, refs, env)
    }

    /// `CheckRebindingProcessGamepad(newKey)` (PlayerInput.cs 1598-1641). Same shape as the keyboard check; a gamepad listen
    /// (XBoxGamepad or XBoxGamepadUI) captures the button or stick or trigger name and does not set `blockKey`.
    pub(crate) fn check_rebinding_process_gamepad(
        &mut self,
        profile: &mut PlayerInputProfile,
        refs: RebindRefs<'_>,
        env: &mut InputEnv,
        new_key: &str,
    ) -> bool {
        self.can_release_rebinding_lock = false;
        if !self.currently_rebinding() {
            return self.navigator_rebinding_lock > 0;
        }
        let mode = self.listening_input_mode;
        if mode == InputMode::XBoxGamepad || mode == InputMode::XBoxGamepadUI {
            self.capture_bind(profile, env, mode, new_key);
        }
        self.finish_rebinding(profile, refs, env)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input_state::InputEnv;
    use crate::player_input_profiles::InputProfiles;
    use crate::input_state::MouseState;
    use crate::raw_input::RawInput;
    use crate::xna_gen::Keys;

    /// A temp folder for a test's profile file, removed by the caller.
    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("trs_input_9d1_rebinding_{}_{}", std::process::id(), name));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn initialized(name: &str) -> (InputProfiles, std::path::PathBuf) {
        let dir = temp_dir(name);
        let mut profiles = InputProfiles::new();
        profiles.initialize(&dir);
        (profiles, dir)
    }

    fn list(profiles: &InputProfiles, mode: InputMode, trigger: &str) -> Vec<String> {
        profiles.current_profile().unwrap().mode(mode).key_status.get(trigger).unwrap().clone()
    }

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn fix_keys_conflict_removes_the_shared_key_from_both_binds() {
        let (mut profiles, dir) = initialized("conflict_unit");
        let profile = profiles.current_profile_mut().unwrap();
        profile.mode_mut(InputMode::Keyboard).key_status.set("MouseLeft", strings(&["Q", "A"]));
        profile.mode_mut(InputMode::Keyboard).key_status.set("MouseRight", strings(&["A", "B"]));
        fix_keys_conflict(profile, InputMode::Keyboard, &["MouseLeft", "MouseRight"]);
        assert_eq!(list(&profiles, InputMode::Keyboard, "MouseLeft"), strings(&["Q"]), "A is shared: removed from MouseLeft");
        assert_eq!(list(&profiles, InputMode::Keyboard, "MouseRight"), strings(&["B"]), "and from MouseRight");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn capture_on_a_listened_keyboard_bind_writes_the_key_and_ends_the_listen() {
        let (mut profiles, dir) = initialized("capture_keyboard");
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        env.ui_link_current_point = 7;
        state.listen_for(Some("Jump"), InputMode::Keyboard);
        let refs = RebindRefs { originals: &profiles.original_profiles, selected: profiles.selected_profile() };
        let mut profile = profiles.current_profile().unwrap().clone();
        let lock = state.check_rebinding_process_keyboard(&mut profile, refs, &mut env, "Q");
        assert!(lock, "the capture sets the navigator lock to 3");
        assert_eq!(state.navigator_rebinding_lock, 3);
        assert_eq!(state.memo_of_last_point, 7, "the navigator point is remembered");
        assert_eq!(profile.mode(InputMode::Keyboard).key_status["Jump"], strings(&["Q"]));
        assert!(!state.currently_rebinding(), "ListenFor(null) ends the listen");
        assert_eq!(env.block_key, "Q", "Main.blockKey = newKey");
        assert_eq!(env.effects, vec![InputEffect::PlaySound(12), InputEffect::BindingChange]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_key_already_bound_is_removed_by_the_capture_and_the_bind_can_be_emptied() {
        let (profiles, dir) = initialized("capture_remove");
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        let mut profile = profiles.current_profile().unwrap().clone();
        // The Custom profile is the Redigit preset: Jump is Space on the keyboard (PlayerInput.cs Reset, Redigit, Keyboard).
        assert_eq!(profile.mode(InputMode::Keyboard).key_status["Jump"], strings(&["Space"]));
        state.listen_for(Some("Jump"), InputMode::Keyboard);
        state.check_rebinding_process_keyboard(&mut profile, RebindRefs { originals: &profiles.original_profiles, selected: None }, &mut env, "Space");
        assert!(profile.mode(InputMode::Keyboard).key_status["Jump"].is_empty(), "the second press removes the key");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn escape_is_captured_like_any_key() {
        let (profiles, dir) = initialized("escape");
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        let mut profile = profiles.current_profile().unwrap().clone();
        state.listen_for(Some("Jump"), InputMode::Keyboard);
        state.check_rebinding_process_keyboard(&mut profile, RebindRefs { originals: &profiles.original_profiles, selected: None }, &mut env, Keys::Escape.name());
        assert_eq!(profile.mode(InputMode::Keyboard).key_status["Jump"], strings(&["Escape"]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn conflict_after_a_capture_resets_the_emptied_binds_from_the_redigit_preset() {
        // Listen on MouseRight and press Escape. Redigit keyboard: MouseRight is Mouse2 (PlayerInput.cs 2078), Inventory is
        // Escape (2084). The capture sets MouseRight to Escape, so MouseRight and Inventory share Escape and the conflict rule
        // (1570-1585) removes it from both; both are then empty and FixDerpedRebinds (1550-1568) resets each from
        // "Redigit's Pick" (the selected Custom is not an original): MouseRight back to Mouse2, Inventory back to Escape.
        let (profiles, dir) = initialized("conflict_reset");
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        let mut profile = profiles.current_profile().unwrap().clone();
        assert_eq!(profile.mode(InputMode::Keyboard).key_status["Inventory"], strings(&["Escape"]));
        state.listen_for(Some("MouseRight"), InputMode::Keyboard);
        state.check_rebinding_process_keyboard(&mut profile, RebindRefs { originals: &profiles.original_profiles, selected: None }, &mut env, "Escape");
        assert_eq!(profile.mode(InputMode::Keyboard).key_status["Inventory"], strings(&["Escape"]));
        assert_eq!(profile.mode(InputMode::Keyboard).key_status["MouseRight"], strings(&["Mouse2"]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_gamepad_capture_writes_the_button_and_a_second_press_removes_it() {
        let (profiles, dir) = initialized("capture_gamepad");
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        let mut profile = profiles.current_profile().unwrap().clone();
        let refs = RebindRefs { originals: &profiles.original_profiles, selected: None };
        state.listen_for(Some("Jump"), InputMode::XBoxGamepad);
        assert!(state.check_rebinding_process_gamepad(&mut profile, refs, &mut env, "A"));
        assert_eq!(profile.mode(InputMode::XBoxGamepad).key_status["Jump"], strings(&["A"]));
        assert!(!state.currently_rebinding());
        // The same bind listened again: the button already there is removed.
        state.listen_for(Some("Jump"), InputMode::XBoxGamepad);
        state.check_rebinding_process_gamepad(&mut profile, refs, &mut env, "A");
        assert!(profile.mode(InputMode::XBoxGamepad).key_status["Jump"].is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_keyboard_press_while_a_gamepad_bind_is_listened_runs_only_the_fix() {
        // PlayerInput.cs 1643-1691: the keyboard check with a gamepad listen matches no branch: FixDerpedRebinds and
        // OnBindingChange run, the key is not captured, and the return is the lock (0 here, so the key is processed).
        let (profiles, dir) = initialized("keyboard_during_gamepad_listen");
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        let mut profile = profiles.current_profile().unwrap().clone();
        state.listen_for(Some("Jump"), InputMode::XBoxGamepad);
        let before = profile.mode(InputMode::XBoxGamepad).key_status["Jump"].clone();
        let lock = state.check_rebinding_process_keyboard(&mut profile, RebindRefs { originals: &profiles.original_profiles, selected: None }, &mut env, "Q");
        assert!(!lock);
        assert!(state.currently_rebinding(), "the listen stays");
        assert_eq!(profile.mode(InputMode::XBoxGamepad).key_status["Jump"], before);
        assert_eq!(env.effects, vec![InputEffect::BindingChange]);
        assert_eq!(env.block_key, Keys::None.name(), "no blockKey without a keyboard capture");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_pressed_key_is_captured_by_the_tick_on_the_next_tick() {
        // The keyboard lag (Main.cs 18583-18584): Q read on tick 1 is processed on tick 2, where the listened bind takes it.
        let (mut profiles, dir) = initialized("tick_capture");
        let mut state = InputState::new();
        let mut env = InputEnv { allow_input_processing: true, ..InputEnv::default() };
        state.listen_for(Some("Jump"), InputMode::Keyboard);
        let raw_q = RawInput { keys: vec![Keys::Q], mouse: MouseState::default(), gamepads: Default::default() };
        let raw_none = RawInput { keys: vec![], mouse: MouseState::default(), gamepads: Default::default() };
        let (p, rb, t, l) = profiles.tick_parts();
        state.run_input_tick(p, rb, t, l, &raw_q, &mut env);
        env.effects.clear();
        let (p, rb, t, l) = profiles.tick_parts();
        state.run_input_tick(p, rb, t, l, &raw_none, &mut env);
        assert_eq!(list(&profiles, InputMode::Keyboard, "Jump"), strings(&["Q"]));
        assert!(!state.currently_rebinding());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
impl RebindRefs<'static> {
    /// No originals and no selected name (a profile that is not one of the presets): for the tick tests that never capture.
    pub fn none() -> RebindRefs<'static> {
        static EMPTY: std::sync::OnceLock<OrderedMap<PlayerInputProfile>> = std::sync::OnceLock::new();
        RebindRefs { originals: EMPTY.get_or_init(OrderedMap::new), selected: None }
    }
}
