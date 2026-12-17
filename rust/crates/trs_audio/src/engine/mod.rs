//! `SoundEngine` and `SoundPlayer` (plan 70, 8h3; `Audio/SoundEngine.cs`, `SoundPlayer.cs`). Vanilla's statics become
//! one client-kept struct, [`SoundEngineState`] (also named [`SoundEngine`]); every call takes the [`AudioIo`] bundle
//! (backend, the caller's random stream, the trackable table, the frame values), so nothing here owns a device or a
//! random stream. The legacy player (`LegacySoundPlayer`, parts 8h4a-b) is reached through [`LegacySoundSink`].
//!
//! Faithful quirk kept: `SoundEngine.Update` pauses all tracked sounds and then runs `SoundPlayer.Update`, which drops
//! every tracked sound that is not `Playing`, so sounds paused by a focus loss leave the tracked list and are not
//! resumed (`ResumeAll` finds none). Vanilla does the same.

use crate::backend::{InstanceId, LegacySoundSink};
use crate::env::{AudioIo, Vec2};
use crate::slots::{SlotId, SlotVec};
use crate::styles::{resolve_legacy_call, same_style, LegacySoundStyle, SoundPlayOverrides, StyleRef};
use crate::tracked::{ActiveSound, LoopCondition, SoundInstanceGarbageCollector};

/// `SlotVector<ActiveSound>(4096)`.
pub const TRACKED_CAPACITY: usize = 4096;
/// The range check of `SoundPlayer.Play`: squared distance from the screen centre above this plays nothing.
pub const PLAY_RANGE_SQUARED: f32 = 100_000_000.0;

/// `SoundPlayer`.
pub struct SoundPlayer {
    tracked: SlotVec<ActiveSound>,
}

impl Default for SoundPlayer {
    fn default() -> SoundPlayer {
        SoundPlayer::new()
    }
}

fn in_range(io: &AudioIo, position: Vec2) -> bool {
    let l = &io.env.listener;
    let cx = l.screen_position.x + (l.screen_width / 2) as f32;
    let cy = l.screen_position.y + (l.screen_height / 2) as f32;
    let dx = cx - position.x;
    let dy = cy - position.y;
    dx * dx + dy * dy <= PLAY_RANGE_SQUARED
}

impl SoundPlayer {
    pub fn new() -> SoundPlayer {
        SoundPlayer { tracked: SlotVec::new(TRACKED_CAPACITY) }
    }

    pub fn tracked_count(&self) -> usize {
        self.tracked.len()
    }

    fn add(&mut self, s: Option<ActiveSound>) -> SlotId {
        match s {
            Some(s) => self.tracked.add(s).unwrap_or(SlotId::INVALID),
            None => SlotId::INVALID,
        }
    }

    pub fn play(
        &mut self,
        style: &StyleRef,
        position: Vec2,
        overrides: SoundPlayOverrides,
        io: &mut AudioIo,
        gc: &mut SoundInstanceGarbageCollector,
    ) -> SlotId {
        if io.env.ded_serv || !style.is_trackable() || !in_range(io, position) {
            return SlotId::INVALID;
        }
        let s = ActiveSound::new(style.clone(), position, overrides, io, gc);
        self.add(s)
    }

    pub fn play_looped(
        &mut self,
        style: &StyleRef,
        position: Vec2,
        condition: Option<Box<dyn LoopCondition>>,
        overrides: SoundPlayOverrides,
        io: &mut AudioIo,
        gc: &mut SoundInstanceGarbageCollector,
    ) -> SlotId {
        if io.env.ded_serv || !style.is_trackable() || !in_range(io, position) {
            return SlotId::INVALID;
        }
        let s = ActiveSound::new_looped(style.clone(), position, condition, overrides, io, gc);
        self.add(s)
    }

    pub fn play_global(&mut self, style: &StyleRef, io: &mut AudioIo, gc: &mut SoundInstanceGarbageCollector) -> SlotId {
        if io.env.ded_serv || !style.is_trackable() {
            return SlotId::INVALID;
        }
        let s = ActiveSound::new_global(style.clone(), io, gc);
        self.add(s)
    }

    pub fn get_active_sound(&self, id: SlotId) -> Option<&ActiveSound> {
        self.tracked.get(id)
    }

    /// The owner moves a tracked sound by writing `position` (or `volume`, `pitch`); `update` applies it.
    pub fn get_active_sound_mut(&mut self, id: SlotId) -> Option<&mut ActiveSound> {
        self.tracked.get_mut(id)
    }

    pub fn pause_all(&mut self, io: &mut AudioIo) {
        for (_, s) in self.tracked.iter_mut() {
            s.pause(io.backend);
        }
    }

    pub fn resume_all(&mut self, io: &mut AudioIo) {
        for (_, s) in self.tracked.iter_mut() {
            s.resume(io.backend);
        }
    }

    pub fn stop_all(&mut self, io: &mut AudioIo) {
        for (_, s) in self.tracked.iter_mut() {
            s.stop(io.backend);
        }
        self.tracked.clear();
    }

    /// `Reload` is `StopAll`.
    pub fn reload(&mut self, io: &mut AudioIo) {
        self.stop_all(io);
    }

    /// `Update`: each tracked sound updates, and is removed once it is not playing.
    pub fn update(&mut self, io: &mut AudioIo) {
        for id in self.tracked.ids() {
            let Some(s) = self.tracked.get_mut(id) else { continue };
            s.update(io);
            if !s.is_playing(io.backend) {
                self.tracked.remove(id);
            }
        }
    }

    /// `GetActiveSoundCount`: tracked sounds of this style that are playing.
    pub fn active_sound_count(&self, style: &StyleRef, io: &AudioIo) -> i32 {
        self.tracked.iter().filter(|(_, s)| same_style(s.style(), style) && s.is_playing(&*io.backend)).count() as i32
    }

    /// `FindActiveSound`: the first tracked sound of this style (playing or not).
    pub fn find_active_sound(&self, style: &StyleRef) -> Option<(SlotId, &ActiveSound)> {
        self.tracked.iter().find(|(_, s)| same_style(s.style(), style))
    }
}

/// The client-kept state of the sound engine (`SoundEngine`'s statics plus the player and the collector).
pub struct SoundEngineState {
    pub sound_player: SoundPlayer,
    pub gc: SoundInstanceGarbageCollector,
    /// `SoundEngine.AreSoundsPaused`.
    pub are_sounds_paused: bool,
    /// `SoundEngine.IsAudioSupported` (the caller sets it from its own device test; `TestAudioSupport` is not ported).
    pub is_audio_supported: bool,
}

/// The name vanilla uses for the static class.
pub type SoundEngine = SoundEngineState;

impl SoundEngineState {
    pub fn new(is_audio_supported: bool) -> SoundEngineState {
        SoundEngineState {
            sound_player: SoundPlayer::new(),
            gc: SoundInstanceGarbageCollector::new(),
            are_sounds_paused: false,
            is_audio_supported,
        }
    }

    fn off(&self, io: &AudioIo) -> bool {
        io.env.ded_serv || !self.is_audio_supported
    }

    /// `SoundEngine.Update` without the music engine call (the caller runs `UpdateAudioEngine` first): collect
    /// stopped instances, pause or resume on the focus flag, then update the tracked sounds.
    pub fn update(&mut self, io: &mut AudioIo) {
        if !self.is_audio_supported {
            return;
        }
        self.gc.update(io.backend);
        let pause = io.env.pause_sounds;
        if !self.are_sounds_paused && pause {
            self.sound_player.pause_all(io);
        } else if self.are_sounds_paused && !pause {
            self.sound_player.resume_all(io);
        }
        self.are_sounds_paused = pause;
        self.sound_player.update(io);
    }

    /// `SoundEngine.Reload`.
    pub fn reload(&mut self, io: &mut AudioIo, legacy: &mut dyn LegacySoundSink) {
        if self.is_audio_supported {
            legacy.reload();
            self.sound_player.reload(io);
        }
    }

    /// `PlaySound(LegacySoundStyle, x, y, pitchOffset, volumeScale)` (and the `Vector2` form, which truncates the
    /// position to ints first, as the caller does): resolve the style, then the legacy player plays it.
    pub fn play_sound_style(
        &mut self,
        style: Option<&LegacySoundStyle>,
        x: i32,
        y: i32,
        pitch_offset: f32,
        volume_scale: f32,
        io: &mut AudioIo,
        legacy: &mut dyn LegacySoundSink,
    ) -> Option<InstanceId> {
        let style = style?;
        let call = resolve_legacy_call(style, x, y, pitch_offset, volume_scale, io.rng);
        if self.off(io) {
            return None;
        }
        let id = legacy.play_sound(&call);
        self.track(id)
    }

    /// `LegacySoundPlayer.PlaySound` ends with `SoundInstanceGarbageCollector.Track(instance)` for a started sound;
    /// the sink cannot reach the collector (the engine owns it), so the engine does it for the sink's result.
    fn track(&mut self, id: Option<InstanceId>) -> Option<InstanceId> {
        if let Some(id) = id {
            self.gc.track(id);
        }
        id
    }

    /// `PlaySound(int type, ...)`: straight to the legacy player.
    pub fn play_sound_legacy(
        &mut self,
        call: &crate::styles::LegacyPlayCall,
        io: &AudioIo,
        legacy: &mut dyn LegacySoundSink,
    ) -> Option<InstanceId> {
        if self.off(io) {
            return None;
        }
        let id = legacy.play_sound(call);
        self.track(id)
    }

    pub fn get_active_sound(&self, id: SlotId, io: &AudioIo) -> Option<&ActiveSound> {
        if self.off(io) {
            return None;
        }
        self.sound_player.get_active_sound(id)
    }

    /// `PlayTrackedSound(style, position, overrides)`: the instance cap first, then the player.
    pub fn play_tracked_sound(
        &mut self,
        style: &StyleRef,
        position: Vec2,
        overrides: SoundPlayOverrides,
        io: &mut AudioIo,
    ) -> SlotId {
        if self.off(io) {
            return SlotId::INVALID;
        }
        let max = style.max_tracked_instances();
        if max > 0 && self.sound_player.active_sound_count(style, io) >= max {
            return SlotId::INVALID;
        }
        self.sound_player.play(style, position, overrides, io, &mut self.gc)
    }

    pub fn play_tracked_looped_sound(
        &mut self,
        style: &StyleRef,
        position: Vec2,
        condition: Option<Box<dyn LoopCondition>>,
        overrides: SoundPlayOverrides,
        io: &mut AudioIo,
    ) -> SlotId {
        if self.off(io) {
            return SlotId::INVALID;
        }
        self.sound_player.play_looped(style, position, condition, overrides, io, &mut self.gc)
    }

    /// `PlayTrackedSound(style)`: global.
    pub fn play_tracked_global(&mut self, style: &StyleRef, io: &mut AudioIo) -> SlotId {
        if self.off(io) {
            return SlotId::INVALID;
        }
        self.sound_player.play_global(style, io, &mut self.gc)
    }

    pub fn stop_tracked_sounds(&mut self, io: &mut AudioIo) {
        if !self.off(io) {
            self.sound_player.stop_all(io);
        }
    }

    pub fn stop_ambient_sounds(&mut self, io: &AudioIo, legacy: &mut dyn LegacySoundSink) {
        if !self.off(io) {
            legacy.stop_ambient_sounds();
        }
    }

    pub fn find_active_sound(&self, style: &StyleRef, io: &AudioIo) -> Option<(SlotId, &ActiveSound)> {
        if self.off(io) {
            return None;
        }
        self.sound_player.find_active_sound(style)
    }
}

#[cfg(test)]
mod tests;
