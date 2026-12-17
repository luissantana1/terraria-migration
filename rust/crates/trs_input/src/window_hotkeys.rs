//! Window hotkeys and the view zoom keys (plan 71, sub-step 9b2): `Main.DoUpdate_AltEnter_ToggleFullscreen` (Main.cs
//! 18587-18603), `DoUpdate_F11_ToggleUI` (18604-18627, decision D15/19), `DoUpdate_F10_ToggleFPS` (18694-18716) and
//! `Main.UpdateViewZoomKeys` (16986-16997).
//!
//! Each hotkey is a function over the key list vanilla reads (`Main.keyState`, the focus-gated read that
//! `InputState::run_input_tick` keeps in `InputEnv::key_state`), the release flags it owns, and the caller's gates. It
//! returns the effects in vanilla's order as `HotkeyEvent`s and never performs one: the window toggle, the sound, `hideUI`
//! and `showFrameRate` are applied by the caller (`trs_client`), and `Main.chatRelease` lives in trs_ui's chat machine,
//! so Alt+Enter returns `ClearChatRelease`.
//!
//! Not here, on purpose: `DoUpdate_Enter_ToggleChat` and `DoUpdate_HandleChat` are the chat machine of trs_ui
//! (`chat_input.rs`, 8e2j), which already holds the same rules (Main.cs 18463-18571) with the `GetInputText` closure;
//! the send is the net layer's (step 13). F7, F8 and F9 (developer diagnostics) are not ported (D15).

use crate::triggers::TriggersSet;
use crate::xna_gen::Keys;

/// `SoundEngine.PlaySound(12)`: a toggle of the UI or the frame rate (Main.cs 18615, 18707).
pub const SOUND_TOGGLE: i32 = 12;

/// One effect of a hotkey, in vanilla's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyEvent {
    /// `SoundEngine.PlaySound(id)`.
    PlaySound(i32),
    /// `Main.ToggleFullScreen()` (Main.cs 67757). The caller performs the window change.
    ToggleFullscreen,
    /// `Main.hideUI = !Main.hideUI` (Main.cs 18609-18617). The caller toggles its flag.
    ToggleUi,
    /// `Main.showFrameRate = !Main.showFrameRate` (Main.cs 18700-18704). The caller toggles its flag.
    ToggleFps,
    /// `Main.chatRelease = false` (Main.cs 18594), set when the fullscreen toggle runs. The chat machine clears its flag.
    ClearChatRelease,
}

/// The release flags of the hotkeys (Main's statics, all false at start: Main.cs 1066, 1937, 2171).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HotkeyRelease {
    /// `Main.toggleFullscreen`.
    pub toggle_fullscreen: bool,
    /// `Main.releaseUI`.
    pub release_ui: bool,
    /// `Main.frameRelease`.
    pub frame_release: bool,
}

/// The caller's gates for F10 (Main.cs 18695): the chat box, the sign and the chest are open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HotkeyGates {
    /// `Main.drawingPlayerChat`.
    pub drawing_player_chat: bool,
    /// `Main.editSign`.
    pub edit_sign: bool,
    /// `Main.editChest`.
    pub edit_chest: bool,
}

/// `Main.DoUpdate_AltEnter_ToggleFullscreen` (Main.cs 18587-18603). `key_state` is `Main.keyState` as the caller holds it.
pub fn alt_enter_toggle_fullscreen(release: &mut HotkeyRelease, key_state: &[Keys], out: &mut Vec<HotkeyEvent>) {
    let alt = key_state.contains(&Keys::LeftAlt) || key_state.contains(&Keys::RightAlt);
    if alt && key_state.contains(&Keys::Enter) {
        if release.toggle_fullscreen {
            out.push(HotkeyEvent::ToggleFullscreen);
            out.push(HotkeyEvent::ClearChatRelease);
        }
        release.toggle_fullscreen = false;
    } else {
        release.toggle_fullscreen = true;
    }
}

/// `Main.DoUpdate_F11_ToggleUI` (Main.cs 18604-18627).
pub fn f11_toggle_ui(release: &mut HotkeyRelease, key_state: &[Keys], out: &mut Vec<HotkeyEvent>) {
    if key_state.contains(&Keys::F11) {
        if release.release_ui {
            out.push(HotkeyEvent::ToggleUi);
            out.push(HotkeyEvent::PlaySound(SOUND_TOGGLE));
        }
        release.release_ui = false;
    } else {
        release.release_ui = true;
    }
}

/// `Main.DoUpdate_F10_ToggleFPS` (Main.cs 18694-18716). F10 is ignored while the chat, a sign or a chest is open.
pub fn f10_toggle_fps(release: &mut HotkeyRelease, gates: &HotkeyGates, key_state: &[Keys], out: &mut Vec<HotkeyEvent>) {
    if key_state.contains(&Keys::F10) && !gates.drawing_player_chat && !gates.edit_sign && !gates.edit_chest {
        if release.frame_release {
            out.push(HotkeyEvent::PlaySound(SOUND_TOGGLE));
            out.push(HotkeyEvent::ToggleFps);
        }
        release.frame_release = false;
    } else {
        release.frame_release = true;
    }
}

/// `Utils.Clamp<float>` (Utils.cs 223-233): the maximum is tested first.
fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    if value > max {
        max
    } else if value < min {
        min
    } else {
        value
    }
}

/// `Main.UpdateViewZoomKeys` (Main.cs 16986-16997): zoom in then zoom out, by 0.02, clamped to 1..2. Returns the new
/// `GameZoomTarget` (the caller stores it). Nothing changes outside the fancy UI check.
pub fn update_view_zoom_keys(game_zoom_target: f32, triggers: &TriggersSet, in_fancy_ui: bool) -> f32 {
    if in_fancy_ui {
        return game_zoom_target;
    }
    let num = 0.02_f32;
    let mut target = game_zoom_target;
    if triggers.view_zoom_in() {
        target = clamp_f32(target + num, 1.0, 2.0);
    }
    if triggers.view_zoom_out() {
        target = clamp_f32(target - num, 1.0, 2.0);
    }
    target
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_alt_enter(rel: &mut HotkeyRelease, keys: &[Keys]) -> Vec<HotkeyEvent> {
        let mut out = Vec::new();
        alt_enter_toggle_fullscreen(rel, keys, &mut out);
        out
    }

    /// Alt+Enter: the first press after start does nothing (toggleFullscreen starts false); a release arms it; the next
    /// press toggles the window and clears the chat release. Holding it does not repeat.
    #[test]
    fn alt_enter_needs_a_release_and_does_not_repeat() {
        let mut rel = HotkeyRelease::default();
        let alt_enter = [Keys::LeftAlt, Keys::Enter];
        assert!(run_alt_enter(&mut rel, &alt_enter).is_empty()); // the flag starts false: no toggle
        assert!(run_alt_enter(&mut rel, &[]).is_empty()); // release arms it (no event)
        assert!(rel.toggle_fullscreen);
        assert_eq!(run_alt_enter(&mut rel, &alt_enter), vec![HotkeyEvent::ToggleFullscreen, HotkeyEvent::ClearChatRelease]);
        assert!(run_alt_enter(&mut rel, &alt_enter).is_empty()); // held: no repeat
        assert!(run_alt_enter(&mut rel, &[Keys::RightAlt, Keys::Enter]).is_empty());
    }

    /// Enter alone is not Alt+Enter; the right Alt counts.
    #[test]
    fn alt_enter_needs_alt_and_accepts_right_alt() {
        let mut rel = HotkeyRelease { toggle_fullscreen: true, ..Default::default() };
        assert!(run_alt_enter(&mut rel, &[Keys::Enter]).is_empty());
        assert!(rel.toggle_fullscreen);
        let out = run_alt_enter(&mut rel, &[Keys::RightAlt, Keys::Enter]);
        assert_eq!(out.first(), Some(&HotkeyEvent::ToggleFullscreen));
    }

    /// F11: the first press after start does nothing; each press after a release toggles and plays 12, in that order.
    #[test]
    fn f11_toggles_on_each_press_after_a_release() {
        let mut rel = HotkeyRelease::default();
        let mut out = Vec::new();
        f11_toggle_ui(&mut rel, &[Keys::F11], &mut out);
        assert!(out.is_empty());
        f11_toggle_ui(&mut rel, &[], &mut out);
        f11_toggle_ui(&mut rel, &[Keys::F11], &mut out);
        assert_eq!(out, vec![HotkeyEvent::ToggleUi, HotkeyEvent::PlaySound(12)]);
        out.clear();
        f11_toggle_ui(&mut rel, &[Keys::F11], &mut out); // held
        assert!(out.is_empty());
        f11_toggle_ui(&mut rel, &[], &mut out);
        f11_toggle_ui(&mut rel, &[Keys::F11], &mut out);
        assert_eq!(out, vec![HotkeyEvent::ToggleUi, HotkeyEvent::PlaySound(12)]);
    }

    /// F10: blocked while the chat, a sign or a chest is open. A blocked press takes the else branch, so the release
    /// flag is set again, as in vanilla.
    #[test]
    fn f10_is_blocked_by_the_chat_sign_and_chest() {
        let mut rel = HotkeyRelease { frame_release: true, ..Default::default() };
        let mut out = Vec::new();
        let chat = HotkeyGates { drawing_player_chat: true, ..Default::default() };
        f10_toggle_fps(&mut rel, &chat, &[Keys::F10], &mut out);
        assert!(out.is_empty());
        assert!(rel.frame_release, "blocked press goes to the else branch and re-arms");
        let open = HotkeyGates::default();
        f10_toggle_fps(&mut rel, &open, &[Keys::F10], &mut out);
        assert_eq!(out, vec![HotkeyEvent::PlaySound(12), HotkeyEvent::ToggleFps]);
        assert!(!rel.frame_release);
        let sign = HotkeyGates { edit_sign: true, ..Default::default() };
        out.clear();
        f10_toggle_fps(&mut rel, &sign, &[], &mut out);
        f10_toggle_fps(&mut rel, &sign, &[Keys::F10], &mut out);
        assert!(out.is_empty(), "the sign gate blocks the press");
        let chest = HotkeyGates { edit_chest: true, ..Default::default() };
        f10_toggle_fps(&mut rel, &chest, &[Keys::F10], &mut out);
        assert!(out.is_empty(), "the chest gate blocks the press");
    }

    /// View zoom: 0.02 steps clamped to 1..2; the fancy UI turns the keys off; zoom in is applied before zoom out.
    #[test]
    fn view_zoom_steps_clamp_and_respect_the_fancy_ui() {
        let set = || {
            let mut t = TriggersSet::new();
            t.setup_keys();
            t
        };
        let mut t = set();
        t.set_view_zoom_in(true);
        let z = update_view_zoom_keys(1.0, &t, false);
        assert!((z - 1.02).abs() < 1e-6);
        assert_eq!(update_view_zoom_keys(1.99, &t, false), 2.0);
        assert_eq!(update_view_zoom_keys(1.5, &t, true), 1.5, "fancy UI: no change");
        let mut both = set();
        both.set_view_zoom_in(true);
        both.set_view_zoom_out(true);
        // In then out: 1.5 + 0.02 - 0.02, the same value (float rounding aside).
        assert!((update_view_zoom_keys(1.5, &both, false) - 1.5).abs() < 1e-6);
        let mut out_only = set();
        out_only.set_view_zoom_out(true);
        assert_eq!(update_view_zoom_keys(1.0, &out_only, false), 1.0, "clamped at the minimum");
    }
}
