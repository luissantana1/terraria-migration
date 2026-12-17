//! The music track and cue layer (plan 70, 8h5a): `IAudioTrack`, `CueAudioTrack`, `MusicCueHolder`,
//! `AudioTrackPlayCallback` (`Audio/IAudioTrack.cs`, `CueAudioTrack.cs`, `MusicCueHolder.cs`,
//! `AudioTrackPlayCallback.cs`), written against the small [`MusicBackend`] trait.
//!
//! The backend is what XACT's `SoundBank`, `WaveBank` and `Cue` are to vanilla: it hands out cues by name, and a cue can
//! be played, stopped, paused, resumed and given a `Volume` variable. The live backend (8h2b and 8h9) streams the XWB
//! entry through the mixer; tests use [`fake::FakeMusicBackend`]. Nothing here opens a device.
//!
//! **Cue state law (assumption, flagged for the live backend).** `Cue.IsPlaying` stays true while a cue is paused (XACT
//! keeps the PLAYING flag and adds PAUSED): vanilla's `UpdateAmbientCueState` only reaches its `IsPaused` branch inside
//! the "is playing" branch, and `PauseAll` tests `!IsPaused && IsPlaying`. A new cue is neither playing nor stopped
//! (`UpdateCommonTrackTowardStopping` tests `IsPlaying || !IsStopped`, so a cue that was never played counts as
//! ongoing). `Cue.Play` only starts a prepared cue (a playing, paused, stopping or stopped cue ignores it). The fake
//! backend follows this law. Rechecked against FAudio `FACT.c` in 8h1b-g2: `FACTCue_Pause` only sets the PAUSED flag and
//! `FACTSoundBank_Prepare` starts a cue as PREPARED, so all of the above holds.
//!
//! **Open trait.** [`IAudioTrack`] is the extension point the step-14 mod loader adds tracks through; a track brings its
//! own state and needs no backend argument. [`CueAudioTrack`] is the vanilla implementation over a shared backend.

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::music_state::MusicState;

/// A failure inside the music backend or an index fault: vanilla throws, `Main.UpdateAudio` catches it and counts it in
/// `musicError`. The text is what the exception would log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioError(pub String);

impl AudioError {
    pub fn new(text: &str) -> AudioError {
        AudioError(text.to_string())
    }

    /// `IndexOutOfRangeException` (an array index the C# would have faulted on).
    pub fn index() -> AudioError {
        AudioError("System.IndexOutOfRangeException: Index was outside the bounds of the array.".to_string())
    }
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AudioError {}

pub type AudioResult<T = ()> = Result<T, AudioError>;

/// `AudioStopOptions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioStopOptions {
    AsAuthored,
    Immediate,
}

/// A cue object (`Cue`) of the backend. Valid until `release_cue`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CueHandle(pub u32);

/// What the music decisions need from XACT: cues by name from the sound bank, per-cue state and control, the
/// `Volume` variable, and the engine update. State queries cannot fail; control calls can (vanilla's cue methods throw).
pub trait MusicBackend {
    /// `WaveBank.IsPrepared`.
    fn is_prepared(&self) -> bool;
    /// `SoundBank.GetCue(name)`: a new cue in the created state.
    fn get_cue(&mut self, name: &str) -> AudioResult<CueHandle>;
    /// `Cue.Dispose` (also called by [`CueAudioTrack::reuse`] on the abandoned cue, which vanilla leaves to the GC).
    fn release_cue(&mut self, cue: CueHandle);
    /// `Cue.IsPrepared`.
    fn cue_is_prepared(&self, cue: CueHandle) -> bool;
    fn is_playing(&self, cue: CueHandle) -> bool;
    fn is_stopped(&self, cue: CueHandle) -> bool;
    fn is_paused(&self, cue: CueHandle) -> bool;
    fn play(&mut self, cue: CueHandle) -> AudioResult;
    fn stop(&mut self, cue: CueHandle, options: AudioStopOptions) -> AudioResult;
    fn pause(&mut self, cue: CueHandle) -> AudioResult;
    fn resume(&mut self, cue: CueHandle) -> AudioResult;
    /// `Cue.SetVariable(name, value)` (vanilla only sets `"Volume"`).
    fn set_variable(&mut self, cue: CueHandle, name: &str, value: f32) -> AudioResult;
    /// `AudioEngine.Update`.
    fn update_engine(&mut self) -> AudioResult;
}

/// The backend as the track objects share it. One client thread drives the music tick; the lock is uncontended.
pub type SharedMusicBackend = Arc<Mutex<dyn MusicBackend + Send>>;

/// Locks a shared backend (a poisoned lock is taken over: a panic elsewhere must not silence the music).
pub fn lock_backend(b: &SharedMusicBackend) -> std::sync::MutexGuard<'_, dyn MusicBackend + Send + 'static> {
    b.lock().unwrap_or_else(|e| e.into_inner())
}

/// `IAudioTrack`. Open for mods. Methods that vanilla's cue can throw from return an [`AudioResult`].
pub trait IAudioTrack: Send {
    fn is_playing(&self) -> bool;
    fn is_stopped(&self) -> bool;
    fn is_paused(&self) -> bool;
    fn stop(&mut self, options: AudioStopOptions) -> AudioResult;
    fn play(&mut self) -> AudioResult;
    fn pause(&mut self) -> AudioResult;
    fn set_variable(&mut self, variable_name: &str, value: f32) -> AudioResult;
    fn resume(&mut self) -> AudioResult;
    fn reuse(&mut self) -> AudioResult;
    fn update(&mut self) -> AudioResult;
    fn dispose(&mut self);
}

/// `CueAudioTrack`: the track of one sound-bank cue.
pub struct CueAudioTrack {
    backend: SharedMusicBackend,
    cue_name: String,
    cue: Option<CueHandle>,
}

impl CueAudioTrack {
    /// The constructor calls `Reuse()`, which fetches the first cue (a failing `GetCue` makes the constructor throw).
    pub fn new(backend: SharedMusicBackend, cue_name: &str) -> AudioResult<CueAudioTrack> {
        let mut t = CueAudioTrack { backend, cue_name: cue_name.to_string(), cue: None };
        t.reuse()?;
        Ok(t)
    }

    pub fn cue_name(&self) -> &str {
        &self.cue_name
    }

    pub fn cue(&self) -> Option<CueHandle> {
        self.cue
    }

    fn cue_or_fault(&self) -> AudioResult<CueHandle> {
        // `_cue.X` on a null cue is a NullReferenceException in vanilla.
        self.cue.ok_or_else(|| AudioError::new("System.NullReferenceException: Object reference not set to an instance of an object."))
    }
}

impl IAudioTrack for CueAudioTrack {
    fn is_playing(&self) -> bool {
        match self.cue {
            Some(c) => lock_backend(&self.backend).is_playing(c),
            None => false,
        }
    }

    fn is_stopped(&self) -> bool {
        match self.cue {
            Some(c) => lock_backend(&self.backend).is_stopped(c),
            None => false,
        }
    }

    fn is_paused(&self) -> bool {
        match self.cue {
            Some(c) => lock_backend(&self.backend).is_paused(c),
            None => false,
        }
    }

    fn stop(&mut self, options: AudioStopOptions) -> AudioResult {
        let c = self.cue_or_fault()?;
        lock_backend(&self.backend).stop(c, options)
    }

    fn play(&mut self) -> AudioResult {
        let c = self.cue_or_fault()?;
        lock_backend(&self.backend).play(c)
    }

    fn pause(&mut self) -> AudioResult {
        let c = self.cue_or_fault()?;
        lock_backend(&self.backend).pause(c)
    }

    fn set_variable(&mut self, variable_name: &str, value: f32) -> AudioResult {
        let c = self.cue_or_fault()?;
        lock_backend(&self.backend).set_variable(c, variable_name, value)
    }

    fn resume(&mut self) -> AudioResult {
        let c = self.cue_or_fault()?;
        lock_backend(&self.backend).resume(c)
    }

    /// Stops the current cue immediately (if there is one) and fetches a fresh cue by name.
    fn reuse(&mut self) -> AudioResult {
        if self.cue.is_some() {
            self.stop(AudioStopOptions::Immediate)?;
        }
        let mut b = lock_backend(&self.backend);
        let fresh = b.get_cue(&self.cue_name)?;
        if let Some(old) = self.cue.replace(fresh) {
            b.release_cue(old);
        }
        Ok(())
    }

    fn update(&mut self) -> AudioResult {
        Ok(())
    }

    /// Vanilla's `Dispose` is empty (the cue is left to the sound bank); so is this.
    fn dispose(&mut self) {}
}

/// `MusicCueHolder`. Not used by the game (no caller in the pristine source); ported for completeness.
pub struct MusicCueHolder {
    backend: SharedMusicBackend,
    cue_name: String,
    loaded: Option<CueHandle>,
    last_set_volume: f32,
}

impl MusicCueHolder {
    pub fn new(backend: SharedMusicBackend, cue_name: &str) -> MusicCueHolder {
        MusicCueHolder { backend, cue_name: cue_name.to_string(), loaded: None, last_set_volume: 0.0 }
    }

    pub fn is_playing(&self) -> bool {
        match self.loaded {
            Some(c) => lock_backend(&self.backend).is_playing(c),
            None => false,
        }
    }

    pub fn is_ongoing(&self) -> bool {
        match self.loaded {
            Some(c) => {
                let b = lock_backend(&self.backend);
                b.is_playing(c) || !b.is_stopped(c)
            }
            None => false,
        }
    }

    pub fn last_set_volume(&self) -> f32 {
        self.last_set_volume
    }

    /// Errors are swallowed (`try { } catch (Exception) { }`).
    pub fn pause(&mut self) {
        let Some(c) = self.loaded else { return };
        let mut b = lock_backend(&self.backend);
        if b.is_paused(c) || !b.is_playing(c) {
            return;
        }
        let _ = b.pause(c);
    }

    /// Errors are swallowed.
    pub fn resume(&mut self) {
        let Some(c) = self.loaded else { return };
        let mut b = lock_backend(&self.backend);
        if !b.is_paused(c) {
            return;
        }
        let _ = b.resume(c);
    }

    pub fn stop(&mut self) -> AudioResult {
        if let Some(c) = self.loaded {
            self.set_volume(0.0)?;
            lock_backend(&self.backend).stop(c, AudioStopOptions::Immediate)?;
        }
        Ok(())
    }

    pub fn restart_and_try_playing(&mut self, volume: f32) -> AudioResult {
        self.purge_cue()?;
        self.try_playing(volume)
    }

    fn purge_cue(&mut self) -> AudioResult {
        if let Some(c) = self.loaded {
            let mut b = lock_backend(&self.backend);
            b.stop(c, AudioStopOptions::Immediate)?;
            b.release_cue(c);
            self.loaded = None;
        }
        Ok(())
    }

    pub fn play(&mut self, volume: f32) -> AudioResult {
        self.load_track(false)?;
        self.set_volume(volume)?;
        let c = self.loaded.ok_or_else(AudioError::index)?;
        lock_backend(&self.backend).play(c)
    }

    pub fn try_playing(&mut self, volume: f32) -> AudioResult {
        self.load_track(false)?;
        let c = self.loaded.ok_or_else(AudioError::index)?;
        let prepared = lock_backend(&self.backend).cue_is_prepared(c);
        if prepared {
            self.set_volume(volume)?;
            let mut b = lock_backend(&self.backend);
            if !b.is_playing(c) {
                b.play(c)?;
            }
        }
        Ok(())
    }

    pub fn set_volume(&mut self, volume: f32) -> AudioResult {
        self.last_set_volume = volume;
        if let Some(c) = self.loaded {
            lock_backend(&self.backend).set_variable(c, "Volume", volume)?;
        }
        Ok(())
    }

    fn load_track(&mut self, force_reload: bool) -> AudioResult {
        if force_reload || self.loaded.is_none() {
            self.loaded = Some(lock_backend(&self.backend).get_cue(&self.cue_name)?);
        }
        Ok(())
    }
}

/// `AudioTrackPlayCallback(trackIndex, sequentialTimesPlayed)`. Vanilla's callbacks (`RainbowBoulderMusicPlayCallback`)
/// write `Main` statics; here they get the client-kept [`MusicState`]. Open for mods.
pub type AudioTrackPlayCallback = Box<dyn FnMut(usize, i32, &mut MusicState) + Send>;

/// A callback call that [`crate::music_system::LegacyAudioSystem::update_common_track`] decided to make: the system
/// cannot run it itself (the caller holds the state the fade lives in), so it returns it; vanilla runs the callback at
/// the same point, right after `Play()` and before the loop count is incremented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayEvent {
    pub track: usize,
    /// `TrackLoopCounts[i]` before the increment (0 on the first play after a stop).
    pub sequential_times_played: i32,
}

/// A scripted music backend for tests (never a device).
#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum CueState {
        Created,
        Playing,
        Paused,
        Stopped,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub enum Ev {
        GetCue(String, CueHandle),
        Release(CueHandle),
        Play(CueHandle),
        Stop(CueHandle, AudioStopOptions),
        Pause(CueHandle),
        Resume(CueHandle),
        Var(CueHandle, String, f32),
        UpdateEngine,
    }

    #[derive(Clone, Debug)]
    pub struct FakeCue {
        pub name: String,
        pub state: CueState,
        pub volume: f32,
        pub released: bool,
    }

    pub struct FakeMusicBackend {
        pub prepared: bool,
        pub cues: Vec<FakeCue>,
        pub log: Vec<Ev>,
        /// The next this-many control calls fail (vanilla's cue methods throw).
        pub fail_calls: u32,
    }

    impl FakeMusicBackend {
        pub fn new() -> FakeMusicBackend {
            FakeMusicBackend { prepared: true, cues: Vec::new(), log: Vec::new(), fail_calls: 0 }
        }

        /// The newest cue made for a name.
        pub fn cue_named(&self, name: &str) -> Option<CueHandle> {
            self.cues.iter().rposition(|c| c.name == name && !c.released).map(|i| CueHandle(i as u32))
        }

        pub fn state_of(&self, name: &str) -> Option<CueState> {
            self.cue_named(name).map(|c| self.cues[c.0 as usize].state)
        }

        pub fn volume_of(&self, name: &str) -> Option<f32> {
            self.cue_named(name).map(|c| self.cues[c.0 as usize].volume)
        }

        pub fn count(&self, f: impl Fn(&Ev) -> bool) -> usize {
            self.log.iter().filter(|e| f(e)).count()
        }

        fn fail(&mut self) -> AudioResult {
            if self.fail_calls > 0 {
                self.fail_calls -= 1;
                Err(AudioError::new("fake backend failure"))
            } else {
                Ok(())
            }
        }
    }

    impl MusicBackend for FakeMusicBackend {
        fn is_prepared(&self) -> bool {
            self.prepared
        }
        fn get_cue(&mut self, name: &str) -> AudioResult<CueHandle> {
            self.fail()?;
            let h = CueHandle(self.cues.len() as u32);
            self.cues.push(FakeCue { name: name.to_string(), state: CueState::Created, volume: 1.0, released: false });
            self.log.push(Ev::GetCue(name.to_string(), h));
            Ok(h)
        }
        fn release_cue(&mut self, cue: CueHandle) {
            self.cues[cue.0 as usize].released = true;
            self.log.push(Ev::Release(cue));
        }
        fn cue_is_prepared(&self, _cue: CueHandle) -> bool {
            self.prepared
        }
        fn is_playing(&self, cue: CueHandle) -> bool {
            matches!(self.cues[cue.0 as usize].state, CueState::Playing | CueState::Paused)
        }
        fn is_stopped(&self, cue: CueHandle) -> bool {
            self.cues[cue.0 as usize].state == CueState::Stopped
        }
        fn is_paused(&self, cue: CueHandle) -> bool {
            self.cues[cue.0 as usize].state == CueState::Paused
        }
        fn play(&mut self, cue: CueHandle) -> AudioResult {
            self.fail()?;
            // `FACTCue_Play`: only a prepared cue starts; the call is logged either way (FNA ignores its error code).
            if self.cues[cue.0 as usize].state == CueState::Created {
                self.cues[cue.0 as usize].state = CueState::Playing;
            }
            self.log.push(Ev::Play(cue));
            Ok(())
        }
        fn stop(&mut self, cue: CueHandle, options: AudioStopOptions) -> AudioResult {
            self.fail()?;
            self.cues[cue.0 as usize].state = CueState::Stopped;
            self.log.push(Ev::Stop(cue, options));
            Ok(())
        }
        fn pause(&mut self, cue: CueHandle) -> AudioResult {
            self.fail()?;
            if self.cues[cue.0 as usize].state == CueState::Playing {
                self.cues[cue.0 as usize].state = CueState::Paused;
            }
            self.log.push(Ev::Pause(cue));
            Ok(())
        }
        fn resume(&mut self, cue: CueHandle) -> AudioResult {
            self.fail()?;
            if self.cues[cue.0 as usize].state == CueState::Paused {
                self.cues[cue.0 as usize].state = CueState::Playing;
            }
            self.log.push(Ev::Resume(cue));
            Ok(())
        }
        fn set_variable(&mut self, cue: CueHandle, name: &str, value: f32) -> AudioResult {
            self.fail()?;
            if name == "Volume" {
                self.cues[cue.0 as usize].volume = value;
            }
            self.log.push(Ev::Var(cue, name.to_string(), value));
            Ok(())
        }
        fn update_engine(&mut self) -> AudioResult {
            self.fail()?;
            self.log.push(Ev::UpdateEngine);
            Ok(())
        }
    }

    /// A shared fake plus the same object as a trait-object handle.
    pub fn shared() -> (Arc<Mutex<FakeMusicBackend>>, SharedMusicBackend) {
        let f = Arc::new(Mutex::new(FakeMusicBackend::new()));
        let s: SharedMusicBackend = f.clone();
        (f, s)
    }
}

#[cfg(test)]
mod tests {
    use super::fake::*;
    use super::*;

    #[test]
    fn cue_track_constructor_fetches_a_cue_and_reuse_replaces_it() {
        let (f, s) = shared();
        let mut t = CueAudioTrack::new(s, "Music_7").unwrap();
        assert_eq!(f.lock().unwrap().cues.len(), 1);
        assert!(!t.is_playing() && !t.is_stopped() && !t.is_paused());
        t.play().unwrap();
        assert!(t.is_playing());
        t.reuse().unwrap();
        // The old cue was stopped immediately, then released; a new created cue is current.
        let g = f.lock().unwrap();
        assert_eq!(g.cues.len(), 2);
        assert_eq!(g.cues[0].state, CueState::Stopped);
        assert!(g.cues[0].released);
        drop(g);
        assert!(!t.is_playing() && !t.is_stopped());
        assert_eq!(t.cue(), Some(CueHandle(1)));
    }

    #[test]
    fn paused_cue_counts_as_playing_and_paused() {
        let (_f, s) = shared();
        let mut t = CueAudioTrack::new(s, "Music_1").unwrap();
        t.play().unwrap();
        t.pause().unwrap();
        assert!(t.is_playing() && t.is_paused());
        t.resume().unwrap();
        assert!(t.is_playing() && !t.is_paused());
    }

    #[test]
    fn holder_follows_vanilla_rules() {
        let (f, s) = shared();
        let mut h = MusicCueHolder::new(s, "Music_3");
        assert!(!h.is_playing() && !h.is_ongoing());
        h.try_playing(0.5).unwrap();
        assert!(h.is_playing());
        assert_eq!(f.lock().unwrap().volume_of("Music_3"), Some(0.5));
        // A second TryPlaying does not play again.
        h.try_playing(0.25).unwrap();
        assert_eq!(f.lock().unwrap().count(|e| matches!(e, Ev::Play(_))), 1);
        h.pause();
        assert!(f.lock().unwrap().state_of("Music_3") == Some(CueState::Paused));
        h.resume();
        h.stop().unwrap();
        assert_eq!(h.last_set_volume(), 0.0);
        assert!(!h.is_playing() && !h.is_ongoing());
        // Not prepared: TryPlaying sets nothing.
        f.lock().unwrap().prepared = false;
        let mut h2 = MusicCueHolder::new(f.clone(), "Music_4");
        h2.try_playing(1.0).unwrap();
        assert!(!h2.is_playing());
        f.lock().unwrap().prepared = true;
        h2.restart_and_try_playing(1.0).unwrap();
        assert!(h2.is_playing());
    }

    #[test]
    fn backend_failures_surface() {
        let (f, s) = shared();
        let mut t = CueAudioTrack::new(s, "Music_2").unwrap();
        f.lock().unwrap().fail_calls = 1;
        assert!(t.play().is_err());
        assert!(t.play().is_ok());
    }
}
