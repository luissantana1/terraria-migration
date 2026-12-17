//! `FocusHelper` audio rules (plan 70, 8h8a; `FocusHelper.cs` 8-31 and 85-109): pure functions of the window-focus
//! value the platform layer supplies and the few vanilla settings they read.
//!
//! Connection to the other parts: `FocusOutputs` is the one place those values are computed each tick. The caller
//! copies them into the structs the other parts read: `MusicEnv::allow_music` (8h5b, `FocusHelper.AllowMusic`),
//! `FrameEnv::pause_sounds` (8h3 engine, `FocusHelper.PauseSounds`), and `LegacyEnv::quiet_ambient_sounds` and
//! `allow_input_processing` (8h4 prologue). `apply_*` do that copy so no site recomputes a rule.

use crate::env::FrameEnv;
use crate::legacy_player::LegacyEnv;
use crate::update_audio::MusicEnv;

/// What the `FocusHelper` audio properties read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusEnv {
    /// `FocusHelper.IsSelectedApplication` (set by the window layer from the focus events; `FocusHelper.cs` 10).
    pub is_selected_application: bool,
    /// `Main.gamePaused` (`GameplayActive`, 16-23).
    pub game_paused: bool,
    /// `Main.netMode` (`PauseSounds`, 99-106: 0 = single player).
    pub net_mode: i32,
    /// `Main.SettingPlayWhenUnfocused` (`AllowAudioUnfocused`, 25).
    pub setting_play_when_unfocused: bool,
}

impl Default for FocusEnv {
    /// A focused, running single-player client.
    fn default() -> FocusEnv {
        FocusEnv { is_selected_application: true, game_paused: false, net_mode: 0, setting_play_when_unfocused: false }
    }
}

/// The values the audio parts read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusOutputs {
    /// `GameplayActive`: `IsSelectedApplication && !Main.gamePaused`.
    pub gameplay_active: bool,
    /// `AllowAudioUnfocused`: `Main.SettingPlayWhenUnfocused`.
    pub allow_audio_unfocused: bool,
    /// `AllowMusic` (85-93): focused, else `AllowAudioUnfocused`.
    pub allow_music: bool,
    /// `PauseSounds` (95-103): `!GameplayActive && netMode == 0`.
    pub pause_sounds: bool,
    /// `QuietAmbientSounds` (109): `!IsSelectedApplication`.
    pub quiet_ambient_sounds: bool,
    /// `AllowInputProcessing` (111): `IsSelectedApplication` (read by the menu tick in the sound prologue).
    pub allow_input_processing: bool,
}

pub fn gameplay_active(e: &FocusEnv) -> bool {
    e.is_selected_application && !e.game_paused
}

pub fn allow_music(e: &FocusEnv) -> bool {
    if !e.is_selected_application {
        return e.setting_play_when_unfocused;
    }
    true
}

pub fn pause_sounds(e: &FocusEnv) -> bool {
    if !gameplay_active(e) {
        return e.net_mode == 0;
    }
    false
}

pub fn quiet_ambient_sounds(e: &FocusEnv) -> bool {
    !e.is_selected_application
}

pub fn compute(e: &FocusEnv) -> FocusOutputs {
    FocusOutputs {
        gameplay_active: gameplay_active(e),
        allow_audio_unfocused: e.setting_play_when_unfocused,
        allow_music: allow_music(e),
        pause_sounds: pause_sounds(e),
        quiet_ambient_sounds: quiet_ambient_sounds(e),
        allow_input_processing: e.is_selected_application,
    }
}

impl FocusOutputs {
    /// Fill the focus field `UpdateAudio` reads (8h5b).
    pub fn apply_music(&self, m: &mut MusicEnv) {
        m.allow_music = self.allow_music;
    }

    /// Fill the focus fields the `PlaySound` prologue and arms read (8h4).
    pub fn apply_legacy(&self, l: &mut LegacyEnv) {
        l.quiet_ambient_sounds = self.quiet_ambient_sounds;
        l.allow_input_processing = self.allow_input_processing;
    }

    /// Fill the focus field the sound engine's per-tick update reads (8h3).
    pub fn apply_frame(&self, f: &mut FrameEnv<'_>) {
        f.pause_sounds = self.pause_sounds;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(sel: bool, paused: bool, net: i32, unfocused: bool) -> FocusEnv {
        FocusEnv { is_selected_application: sel, game_paused: paused, net_mode: net, setting_play_when_unfocused: unfocused }
    }

    /// All 16 combinations against the C# expressions written out.
    #[test]
    fn truth_table() {
        for bits in 0..16u32 {
            let (sel, paused, unfocused) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
            let net = if bits & 8 != 0 { 1 } else { 0 };
            let o = compute(&env(sel, paused, net, unfocused));
            assert_eq!(o.gameplay_active, sel && !paused);
            assert_eq!(o.allow_music, if sel { true } else { unfocused });
            assert_eq!(o.pause_sounds, !(sel && !paused) && net == 0);
            assert_eq!(o.quiet_ambient_sounds, !sel);
            assert_eq!(o.allow_input_processing, sel);
            assert_eq!(o.allow_audio_unfocused, unfocused);
        }
    }

    #[test]
    fn named_cases() {
        // Focused and running: everything on, nothing paused or quiet.
        let o = compute(&FocusEnv::default());
        assert!(o.allow_music && !o.pause_sounds && !o.quiet_ambient_sounds);
        // Focus lost, setting off: music off, sounds pause in single player, ambience quiet.
        let o = compute(&env(false, false, 0, false));
        assert!(!o.allow_music && o.pause_sounds && o.quiet_ambient_sounds);
        // Same with "play when unfocused": music stays on.
        assert!(compute(&env(false, false, 0, true)).allow_music);
        // Focus lost in multiplayer: the world keeps running, sounds do not pause.
        assert!(!compute(&env(false, false, 1, false)).pause_sounds);
        // Paused (focused): single player pauses sounds, music still allowed.
        let o = compute(&env(true, true, 0, false));
        assert!(o.pause_sounds && o.allow_music && !o.quiet_ambient_sounds);
    }

    #[test]
    fn apply_fills_the_consumers() {
        let o = compute(&env(false, false, 0, false));
        let mut m = MusicEnv::default();
        o.apply_music(&mut m);
        assert!(!m.allow_music);
        let mut l = LegacyEnv::default();
        o.apply_legacy(&mut l);
        assert!(l.quiet_ambient_sounds && !l.allow_input_processing);
    }
}
