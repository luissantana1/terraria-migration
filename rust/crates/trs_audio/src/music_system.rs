//! `LegacyAudioSystem` and `IAudioSystem` (plan 70, 8h5a; `Audio/LegacyAudioSystem.cs`, `IAudioSystem.cs`): the music
//! track manager. One track per music id (cue per track), the per-track fade helpers `UpdateCommonTrack` and
//! `UpdateCommonTrackTowardStopping`, the ambient helpers, pause and resume, play callbacks and loop counts.
//!
//! Not ported (scope): `DisabledAudioSystem` ("audio off" is no device), the XACT engine construction (`Init`,
//! `ChangeAudioDevice`, `GetAvailableAudioRenderers`: the platform layer owns devices, 8h9), `FindReplacementTrack`'s
//! decoders (8h7 is dropped; [`LegacyAudioSystem::load_from_sources`] takes the finder as a hook for the mod loader).
//!
//! Every method that touches a cue returns an [`AudioResult`]: vanilla's cue calls throw, and `Main.UpdateAudio`
//! catches the exception and counts it in `musicError`.

use crate::music_cue::{
    lock_backend, AudioError, AudioResult, AudioStopOptions, AudioTrackPlayCallback, CueAudioTrack, IAudioTrack, PlayEvent,
    SharedMusicBackend,
};
use crate::music_state::MusicState;

/// What `IAudioSystem` offers `Main`. The vanilla implementation is [`LegacyAudioSystem`]; a mod or a test may supply
/// another (the update code is written against this trait).
pub trait IAudioSystem {
    fn load_cue(&mut self, cue_index: usize, cue_name: &str) -> AudioResult;
    fn pause_all(&mut self, music_fade: &[f32]) -> AudioResult;
    fn resume_all(&mut self, music_fade: &[f32]) -> AudioResult;
    fn update_misc(&mut self) {}
    fn update_audio_engine(&mut self) -> AudioResult;
    fn update_ambient_cue_state(&mut self, i: usize, game_is_active: bool, track_volume: &mut f32, system_volume: f32) -> AudioResult;
    fn update_ambient_cue_toward_stopping(&mut self, i: usize, stopping_speed: f32, track_volume: &mut f32, system_volume: f32) -> AudioResult;
    /// Returns the callback call to make (see [`PlayEvent`]); `fire_play_callback` runs it.
    fn update_common_track(&mut self, active: bool, i: usize, total_volume: f32, temp_fade: &mut f32) -> AudioResult<Option<PlayEvent>>;
    fn update_common_track_toward_stopping(&mut self, i: usize, total_volume: f32, temp_fade: &mut f32, is_main_track_audible: bool, cur_music: i32) -> AudioResult;
    fn is_track_playing(&self, track_index: usize) -> bool;
    fn update(&mut self) -> AudioResult;
    fn set_play_callback(&mut self, track_index: usize, callback: Option<AudioTrackPlayCallback>) -> AudioResult;
    fn fire_play_callback(&mut self, event: PlayEvent, state: &mut MusicState);
}

/// One entry of `AudioTracks`/`DefaultTrackByIndex`: the cue track made by `LoadCue` and an optional replacement
/// (a resource-pack or mod track). The active track is the replacement if there is one, else the default.
struct TrackSlot {
    default: Option<Box<dyn IAudioTrack>>,
    replacement: Option<Box<dyn IAudioTrack>>,
    name: Option<String>,
}

impl TrackSlot {
    fn active(&self) -> Option<&dyn IAudioTrack> {
        match &self.replacement {
            Some(r) => Some(r.as_ref()),
            None => self.default.as_deref(),
        }
    }

    fn active_mut(&mut self) -> Option<&mut (dyn IAudioTrack + 'static)> {
        match &mut self.replacement {
            Some(r) => Some(r.as_mut()),
            None => self.default.as_deref_mut(),
        }
    }
}

/// `LegacyAudioSystem`.
pub struct LegacyAudioSystem {
    backend: SharedMusicBackend,
    slots: Vec<TrackSlot>,
    /// `TrackLoopCounts`.
    track_loop_counts: Vec<i32>,
    /// `PlayCallbacks`.
    play_callbacks: Vec<Option<AudioTrackPlayCallback>>,
    /// `MusicReplayDelay` (declared and never read by vanilla).
    pub music_replay_delay: i32,
}

impl LegacyAudioSystem {
    /// `Init` without the engine: `max_music` empty track slots (`Main.maxMusic`, sized from the music registry).
    pub fn new(backend: SharedMusicBackend, max_music: usize) -> LegacyAudioSystem {
        LegacyAudioSystem {
            backend,
            slots: (0..max_music).map(|_| TrackSlot { default: None, replacement: None, name: None }).collect(),
            track_loop_counts: vec![0; max_music],
            play_callbacks: (0..max_music).map(|_| None).collect(),
            music_replay_delay: 0,
        }
    }

    /// Room for the music of mods after vanilla's; what goes away is stopped.
    pub fn set_count(&mut self, n: usize) {
        for t in self.slots.iter_mut().skip(crate::ids::VANILLA_MUSIC) {
            if let Some(t) = t.active_mut() {
                let _ = t.stop(AudioStopOptions::Immediate);
                t.dispose();
            }
            t.default = None;
        }
        self.slots.resize_with(n, || TrackSlot { default: None, replacement: None, name: None });
        self.track_loop_counts.resize(n, 0);
        self.play_callbacks.resize_with(n, || None);
    }

    pub fn track_count(&self) -> usize {
        self.slots.len()
    }

    pub fn loop_count(&self, i: usize) -> i32 {
        self.track_loop_counts.get(i).copied().unwrap_or(0)
    }

    pub fn track_name(&self, i: usize) -> Option<&str> {
        self.slots.get(i).and_then(|s| s.name.as_deref())
    }

    /// The active track of an index (for tests and the mod loader).
    pub fn track(&self, i: usize) -> Option<&dyn IAudioTrack> {
        self.slots.get(i).and_then(|s| s.active())
    }

    fn prepared(&self) -> bool {
        lock_backend(&self.backend).is_prepared()
    }

    /// `PrepareWaveBank`'s loop ends when the bank is prepared: the caller polls this and calls the engine update
    /// (`update_audio_engine`) between polls, as `Main.LoadMusic_InSteps` does.
    pub fn is_wave_bank_prepared(&self) -> bool {
        self.prepared()
    }

    /// Installs a mod track as the default of an index (a track the mod loader made; mod-ready extension point).
    pub fn set_default_track(&mut self, i: usize, name: &str, track: Box<dyn IAudioTrack>) -> AudioResult {
        let slot = self.slots.get_mut(i).ok_or_else(AudioError::index)?;
        slot.name = Some(name.to_string());
        slot.default = Some(track);
        slot.replacement = None;
        Ok(())
    }

    /// `LoadFromSources`: for every index with a track name, ask `finder` (vanilla: `FindReplacementTrack` over the
    /// resource packs; the path is `Music/<cue name>`) for a replacement; a changed track stops the one it replaces
    /// immediately and a replaced replacement is disposed.
    pub fn load_from_sources<F>(&mut self, mut finder: F) -> AudioResult
    where
        F: FnMut(usize, &str) -> Option<Box<dyn IAudioTrack>>,
    {
        for i in 0..self.slots.len() {
            let Some(name) = self.slots[i].name.clone() else { continue };
            let path = format!("Music/{name}");
            let found = finder(i, &path);
            let slot = &mut self.slots[i];
            let changed = found.is_some() || slot.replacement.is_some();
            if changed {
                if let Some(cur) = slot.active_mut() {
                    cur.stop(AudioStopOptions::Immediate)?;
                }
            }
            if let Some(mut old) = slot.replacement.take() {
                old.dispose();
            }
            slot.replacement = found;
        }
        Ok(())
    }

    /// `LoadFromSources` with no sources (the vanilla install has none: no replacement files exist).
    pub fn load_from_sources_none(&mut self) -> AudioResult {
        self.load_from_sources(|_, _| None)
    }

    fn fade_at(music_fade: &[f32], i: usize) -> AudioResult<f32> {
        music_fade.get(i).copied().ok_or_else(AudioError::index)
    }

    fn slot_mut(&mut self, i: usize) -> AudioResult<&mut TrackSlot> {
        self.slots.get_mut(i).ok_or_else(AudioError::index)
    }
}

impl IAudioSystem for LegacyAudioSystem {
    /// `LoadCue`: a `CueAudioTrack` is the default and active track of the index.
    fn load_cue(&mut self, cue_index: usize, cue_name: &str) -> AudioResult {
        let t = CueAudioTrack::new(self.backend.clone(), cue_name)?;
        let slot = self.slot_mut(cue_index)?;
        slot.name = Some(cue_name.to_string());
        slot.default = Some(Box::new(t));
        slot.replacement = None;
        Ok(())
    }

    /// `PauseAll`: pauses every playing, unpaused track with a fade above 0. Per-track errors are swallowed.
    fn pause_all(&mut self, music_fade: &[f32]) -> AudioResult {
        if !self.prepared() {
            return Ok(());
        }
        for i in 0..self.slots.len() {
            if let Some(t) = self.slots[i].active_mut() {
                if !t.is_paused() && t.is_playing() && Self::fade_at(music_fade, i)? > 0.0 {
                    let _ = t.pause();
                }
            }
        }
        Ok(())
    }

    /// `ResumeAll`: resumes every paused track with a fade above 0. Per-track errors are swallowed.
    fn resume_all(&mut self, music_fade: &[f32]) -> AudioResult {
        if !self.prepared() {
            return Ok(());
        }
        for i in 0..self.slots.len() {
            if let Some(t) = self.slots[i].active_mut() {
                if t.is_paused() && Self::fade_at(music_fade, i)? > 0.0 {
                    let _ = t.resume();
                }
            }
        }
        Ok(())
    }

    fn update_audio_engine(&mut self) -> AudioResult {
        lock_backend(&self.backend).update_engine()
    }

    /// `UpdateAmbientCueState` (the rain and wind loops): off at zero system volume, start when not playing, resume
    /// when paused and the game is active, else fade the track volume up by 0.005 (capped at 1).
    fn update_ambient_cue_state(&mut self, i: usize, game_is_active: bool, track_volume: &mut f32, system_volume: f32) -> AudioResult {
        if !self.prepared() {
            return Ok(());
        }
        let Some(t) = self.slot_mut(i)?.active_mut() else { return Ok(()) };
        if system_volume == 0.0 {
            if t.is_playing() {
                t.stop(AudioStopOptions::Immediate)?;
            }
            return Ok(());
        }
        if !t.is_playing() {
            t.reuse()?;
            t.play()?;
            t.set_variable("Volume", *track_volume * system_volume)?;
            return Ok(());
        }
        if t.is_paused() & game_is_active {
            t.resume()?;
            return Ok(());
        }
        *track_volume += 0.005;
        if *track_volume > 1.0 {
            *track_volume = 1.0;
        }
        t.set_variable("Volume", *track_volume * system_volume)
    }

    /// `UpdateAmbientCueTowardStopping`: fade the track volume down by `stopping_speed` and stop at zero.
    fn update_ambient_cue_toward_stopping(&mut self, i: usize, stopping_speed: f32, track_volume: &mut f32, system_volume: f32) -> AudioResult {
        if !self.prepared() {
            return Ok(());
        }
        let Some(t) = self.slot_mut(i)?.active_mut() else { return Ok(()) };
        if !t.is_playing() {
            *track_volume = 0.0;
            return Ok(());
        }
        if *track_volume > 0.0 {
            *track_volume -= stopping_speed;
            if *track_volume < 0.0 {
                *track_volume = 0.0;
            }
        }
        if *track_volume <= 0.0 {
            t.stop(AudioStopOptions::Immediate)
        } else {
            t.set_variable("Volume", *track_volume * system_volume)
        }
    }

    fn is_track_playing(&self, track_index: usize) -> bool {
        if !self.prepared() {
            return false;
        }
        match self.slots.get(track_index).and_then(|s| s.active()) {
            Some(t) => t.is_playing(),
            None => false,
        }
    }

    /// `UpdateCommonTrack` (the current track): fade up by 0.005 (capped at 1); a track that is not playing is reused,
    /// given its volume and played, and its callback is due (returned); a playing one just gets its volume.
    fn update_common_track(&mut self, active: bool, i: usize, total_volume: f32, temp_fade: &mut f32) -> AudioResult<Option<PlayEvent>> {
        if !self.prepared() {
            return Ok(None);
        }
        if i >= self.slots.len() {
            return Err(AudioError::index());
        }
        let Some(t) = self.slots[i].active_mut() else { return Ok(None) };
        *temp_fade += 0.005;
        if *temp_fade > 1.0 {
            *temp_fade = 1.0;
        }
        if !t.is_playing() & active {
            t.reuse()?;
            t.set_variable("Volume", total_volume)?;
            t.play()?;
            let times = self.track_loop_counts[i];
            let event = self.play_callbacks[i].is_some().then_some(PlayEvent { track: i, sequential_times_played: times });
            self.track_loop_counts[i] += 1;
            Ok(event)
        } else {
            t.set_variable("Volume", total_volume)?;
            Ok(None)
        }
    }

    /// `UpdateCommonTrackTowardStopping` (every track but the current one): while ongoing, fade down by 0.005 if the
    /// main track is audible (or snap to 0 when nothing is the current music), stop at zero and reset the loop count.
    fn update_common_track_toward_stopping(&mut self, i: usize, total_volume: f32, temp_fade: &mut f32, is_main_track_audible: bool, cur_music: i32) -> AudioResult {
        if !self.prepared() {
            return Ok(());
        }
        if i >= self.slots.len() {
            return Err(AudioError::index());
        }
        let Some(t) = self.slots[i].active_mut() else { return Ok(()) };
        if t.is_playing() || !t.is_stopped() {
            if is_main_track_audible {
                *temp_fade -= 0.005;
            } else if cur_music == 0 {
                *temp_fade = 0.0;
            }
            if *temp_fade <= 0.0 {
                *temp_fade = 0.0;
                t.set_variable("Volume", 0.0)?;
                t.stop(AudioStopOptions::Immediate)?;
                self.track_loop_counts[i] = 0;
            } else {
                t.set_variable("Volume", total_volume)?;
            }
        } else {
            *temp_fade = 0.0;
        }
        Ok(())
    }

    /// `Update`: every track's own update (when the wave bank is prepared).
    fn update(&mut self) -> AudioResult {
        if !self.prepared() {
            return Ok(());
        }
        for s in &mut self.slots {
            if let Some(t) = s.active_mut() {
                t.update()?;
            }
        }
        Ok(())
    }

    fn set_play_callback(&mut self, track_index: usize, callback: Option<AudioTrackPlayCallback>) -> AudioResult {
        let slot = self.play_callbacks.get_mut(track_index).ok_or_else(AudioError::index)?;
        *slot = callback;
        Ok(())
    }

    /// Runs the callback of a [`PlayEvent`] (vanilla runs it inside `UpdateCommonTrack`, after `Play()`).
    fn fire_play_callback(&mut self, event: PlayEvent, state: &mut MusicState) {
        if let Some(Some(cb)) = self.play_callbacks.get_mut(event.track) {
            cb(event.track, event.sequential_times_played, state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music_cue::fake::*;
    use crate::music_state::{rainbow_boulder_callback, MusicState};
    use std::sync::{Arc, Mutex};

    fn sys(n: usize) -> (Arc<Mutex<FakeMusicBackend>>, LegacyAudioSystem) {
        let (f, s) = shared();
        let mut a = LegacyAudioSystem::new(s, n);
        for i in 1..n {
            a.load_cue(i, &format!("Music_{i}")).unwrap();
        }
        a.load_from_sources_none().unwrap();
        (f, a)
    }

    #[test]
    fn scripted_fade_up_600_ticks_matches_hand_formula() {
        let (f, mut a) = sys(8);
        let mut fade = 0.0f32;
        let mut expect = 0.0f32;
        for tick in 0..600 {
            let vol = fade * 0.5;
            a.update_common_track(true, 3, vol, &mut fade).unwrap();
            expect += 0.005;
            if expect > 1.0 {
                expect = 1.0;
            }
            assert_eq!(fade, expect, "tick {tick}");
        }
        assert_eq!(fade, 1.0);
        let g = f.lock().unwrap();
        // Played exactly once, volume is the last total passed in.
        assert_eq!(g.count(|e| matches!(e, Ev::Play(_))), 1);
        assert_eq!(g.state_of("Music_3"), Some(CueState::Playing));
        assert!(g.volume_of("Music_3").is_some());
    }

    #[test]
    fn scripted_fade_down_600_ticks_stops_at_zero_and_resets_loop_count() {
        let (f, mut a) = sys(8);
        let mut fade = 1.0f32;
        a.update_common_track(true, 2, 1.0, &mut fade).unwrap();
        assert_eq!(a.loop_count(2), 1);
        let mut expect = fade;
        let mut stopped_at = None;
        for tick in 0..600 {
            a.update_common_track_toward_stopping(2, expect, &mut fade, true, 5).unwrap();
            expect -= 0.005;
            if expect <= 0.0 {
                expect = 0.0;
            }
            assert_eq!(fade, expect, "tick {tick}");
            if stopped_at.is_none() && fade == 0.0 {
                stopped_at = Some(tick);
            }
        }
        assert!(stopped_at.is_some());
        assert_eq!(a.loop_count(2), 0);
        assert_eq!(f.lock().unwrap().state_of("Music_2"), Some(CueState::Stopped));
        // Afterwards the track is stopped and the fade stays 0 without more calls to the cue.
        let n = f.lock().unwrap().log.len();
        a.update_common_track_toward_stopping(2, 0.0, &mut fade, true, 5).unwrap();
        assert_eq!(f.lock().unwrap().log.len(), n);
    }

    #[test]
    fn toward_stopping_snaps_to_zero_only_when_no_current_music() {
        let (_f, mut a) = sys(8);
        let mut fade = 0.8f32;
        a.update_common_track(true, 4, 0.8, &mut fade).unwrap();
        let mut f2 = 0.8f32;
        a.update_common_track_toward_stopping(4, 0.8, &mut f2, false, 5).unwrap();
        assert_eq!(f2, 0.8, "main track silent but music selected: no fade");
        a.update_common_track_toward_stopping(4, 0.8, &mut f2, false, 0).unwrap();
        assert_eq!(f2, 0.0);
    }

    #[test]
    fn never_played_cue_counts_as_ongoing() {
        let (f, mut a) = sys(8);
        let mut fade = 0.5f32;
        a.update_common_track_toward_stopping(6, 0.5, &mut fade, true, 1).unwrap();
        assert_eq!(fade, 0.495);
        assert_eq!(f.lock().unwrap().volume_of("Music_6"), Some(0.5));
    }

    #[test]
    fn callbacks_fire_on_first_play_with_loop_counts() {
        let (f, mut a) = sys(105);
        a.set_play_callback(102, Some(rainbow_boulder_callback())).unwrap();
        let mut st = MusicState::new(105);
        let mut fade = 0.0f32;
        // First play: times 0.
        let ev = a.update_common_track(true, 102, 1.0, &mut fade).unwrap();
        assert_eq!(ev, Some(PlayEvent { track: 102, sequential_times_played: 0 }));
        a.fire_play_callback(ev.unwrap(), &mut st);
        assert_eq!(st.music_fade[102], 1.0);
        assert!(!st.finished_rainbow_boulder_start);
        // Still playing: no event.
        assert_eq!(a.update_common_track(true, 102, 1.0, &mut fade).unwrap(), None);
        // The cue ends by itself (stopped, not by the system): next tick replays, times 1.
        let name_cue = f.lock().unwrap().cue_named("Music_102").unwrap();
        f.lock().unwrap().cues[name_cue.0 as usize].state = CueState::Stopped;
        let ev = a.update_common_track(true, 102, 1.0, &mut fade).unwrap().unwrap();
        assert_eq!(ev.sequential_times_played, 1);
        a.fire_play_callback(ev, &mut st);
        assert!(st.finished_rainbow_boulder_start);
        assert_eq!(st.cur_music, 103);
        // A track without a callback returns none but counts.
        let mut f5 = 0.0;
        assert_eq!(a.update_common_track(true, 5, 1.0, &mut f5).unwrap(), None);
        assert_eq!(a.loop_count(5), 1);
    }

    #[test]
    fn inactive_does_not_start() {
        let (f, mut a) = sys(8);
        let mut fade = 0.0f32;
        a.update_common_track(false, 1, 1.0, &mut fade).unwrap();
        assert_eq!(fade, 0.005);
        assert_eq!(f.lock().unwrap().count(|e| matches!(e, Ev::Play(_))), 0);
        assert_eq!(a.loop_count(1), 0);
    }

    #[test]
    fn pause_all_and_resume_all_follow_fades() {
        let (f, mut a) = sys(8);
        let mut fade = [0.0f32; 8];
        for i in [1usize, 2] {
            a.update_common_track(true, i, 1.0, &mut fade[i]).unwrap();
        }
        fade[2] = 0.0; // faded out: not paused
        a.pause_all(&fade).unwrap();
        assert_eq!(f.lock().unwrap().state_of("Music_1"), Some(CueState::Paused));
        assert_eq!(f.lock().unwrap().state_of("Music_2"), Some(CueState::Playing));
        a.resume_all(&fade).unwrap();
        assert_eq!(f.lock().unwrap().state_of("Music_1"), Some(CueState::Playing));
        // Not prepared: nothing.
        f.lock().unwrap().prepared = false;
        let n = f.lock().unwrap().log.len();
        a.pause_all(&fade).unwrap();
        a.resume_all(&fade).unwrap();
        assert_eq!(f.lock().unwrap().log.len(), n);
        assert!(!a.is_track_playing(1));
        // Short fade array faults like an IndexOutOfRange.
        f.lock().unwrap().prepared = true;
        assert!(a.pause_all(&fade[..1]).is_err());
    }

    #[test]
    fn ambient_start_ramp_stop() {
        let (f, mut a) = sys(50);
        let mut vol = 0.0f32;
        // Not playing: reuse, play, volume = 0 * system.
        a.update_ambient_cue_state(28, true, &mut vol, 0.5).unwrap();
        assert_eq!(f.lock().unwrap().state_of("Music_28"), Some(CueState::Playing));
        assert_eq!(vol, 0.0);
        // Playing: ramp 0.005 a tick, capped.
        for _ in 0..300 {
            a.update_ambient_cue_state(28, true, &mut vol, 0.5).unwrap();
        }
        assert_eq!(vol, 1.0);
        assert_eq!(f.lock().unwrap().volume_of("Music_28"), Some(0.5));
        // Paused while the game is active: resume only.
        a.pause_all(&{
            let mut v = vec![0.0f32; 50];
            v[28] = 1.0;
            v
        })
        .unwrap();
        let before = vol;
        a.update_ambient_cue_state(28, true, &mut vol, 0.5).unwrap();
        assert_eq!(vol, before);
        assert_eq!(f.lock().unwrap().state_of("Music_28"), Some(CueState::Playing));
        // Zero system volume stops it.
        a.update_ambient_cue_state(28, true, &mut vol, 0.0).unwrap();
        assert_eq!(f.lock().unwrap().state_of("Music_28"), Some(CueState::Stopped));
        // Toward stopping on a stopped track zeroes the volume.
        let mut v2 = 0.7f32;
        a.update_ambient_cue_toward_stopping(28, 0.005, &mut v2, 1.0).unwrap();
        assert_eq!(v2, 0.0);
    }

    #[test]
    fn ambient_toward_stopping_ramps_down_then_stops() {
        let (f, mut a) = sys(50);
        let mut vol = 1.0f32;
        a.update_ambient_cue_state(45, true, &mut vol, 1.0).unwrap();
        let mut ticks = 0;
        while f.lock().unwrap().state_of("Music_45") == Some(CueState::Playing) {
            a.update_ambient_cue_toward_stopping(45, 0.005, &mut vol, 1.0).unwrap();
            ticks += 1;
            assert!(ticks < 1000);
        }
        assert_eq!(vol, 0.0);
        assert!((199..=201).contains(&ticks), "{ticks}");
    }

    #[test]
    fn load_from_sources_replaces_and_stops_default() {
        struct Mod {
            playing: bool,
            disposed: std::sync::Arc<std::sync::atomic::AtomicBool>,
        }
        impl IAudioTrack for Mod {
            fn is_playing(&self) -> bool { self.playing }
            fn is_stopped(&self) -> bool { !self.playing }
            fn is_paused(&self) -> bool { false }
            fn stop(&mut self, _: AudioStopOptions) -> AudioResult { self.playing = false; Ok(()) }
            fn play(&mut self) -> AudioResult { self.playing = true; Ok(()) }
            fn pause(&mut self) -> AudioResult { Ok(()) }
            fn set_variable(&mut self, _: &str, _: f32) -> AudioResult { Ok(()) }
            fn resume(&mut self) -> AudioResult { Ok(()) }
            fn reuse(&mut self) -> AudioResult { Ok(()) }
            fn update(&mut self) -> AudioResult { Ok(()) }
            fn dispose(&mut self) { self.disposed.store(true, std::sync::atomic::Ordering::SeqCst); }
        }
        let (f, mut a) = sys(4);
        let mut fade = 0.0f32;
        a.update_common_track(true, 2, 1.0, &mut fade).unwrap();
        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let fl = flag.clone();
        let mut paths = Vec::new();
        a.load_from_sources(|i, p| {
            paths.push(p.to_string());
            (i == 2).then(|| Box::new(Mod { playing: false, disposed: fl.clone() }) as Box<dyn IAudioTrack>)
        })
        .unwrap();
        assert_eq!(paths, ["Music/Music_1", "Music/Music_2", "Music/Music_3"]);
        // The default cue of index 2 was stopped immediately; the mod track is active now.
        assert_eq!(f.lock().unwrap().state_of("Music_2"), Some(CueState::Stopped));
        a.update_common_track(true, 2, 1.0, &mut fade).unwrap();
        assert!(a.track(2).unwrap().is_playing());
        assert!(!flag.load(std::sync::atomic::Ordering::SeqCst));
        // Reloading with no replacement stops and disposes the mod track and brings the default back.
        a.load_from_sources_none().unwrap();
        assert!(flag.load(std::sync::atomic::Ordering::SeqCst));
        assert!(!a.track(2).unwrap().is_playing());
    }

    #[test]
    fn backend_error_surfaces_and_missing_track_is_ignored() {
        let (f, mut a) = sys(4);
        let mut fade = 0.0f32;
        f.lock().unwrap().fail_calls = 1;
        assert!(a.update_common_track(true, 1, 1.0, &mut fade).is_err());
        // Track 0 has no cue: a no-op, not an error.
        let mut z = 0.0f32;
        assert_eq!(a.update_common_track(true, 0, 1.0, &mut z).unwrap(), None);
        assert_eq!(z, 0.0);
        assert!(a.update_common_track(true, 9, 1.0, &mut z).is_err());
    }
}
