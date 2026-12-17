//! `ActiveSound`, `SoundInstanceGarbageCollector`, `VampireSizzleTracker`, `ProjectileAudioTracker` (plan 70, 8h3;
//! `Audio/ActiveSound.cs`, `SoundInstanceGarbageCollector.cs`, `VampireSizzleTracker.cs`, `ProjectileAudioTracker.cs`).

use crate::backend::{AudioBackend, InstanceId, InstanceState};
use crate::env::{AudioIo, Vec2, SOUND_ATTENUATION_DISTANCE};
use crate::ids::SoundType;
use crate::styles::{SoundPlayOverrides, StyleRef};
use crate::env::TrackerWorld;

/// `MathHelper.Clamp` (a NaN passes through, as in XNA).
fn clamp(v: f32, min: f32, max: f32) -> f32 {
    let v = if v > max { max } else { v };
    if v < min {
        min
    } else {
        v
    }
}

/// `ActiveSound.LoopedPlayCondition`: asked once per tick; false stops the sound at once.
pub trait LoopCondition {
    fn is_met(&mut self, world: &dyn TrackerWorld) -> bool;
}

impl<F: FnMut(&dyn TrackerWorld) -> bool> LoopCondition for F {
    fn is_met(&mut self, world: &dyn TrackerWorld) -> bool {
        self(world)
    }
}

/// `VampireSizzleTracker`.
#[derive(Clone, Debug)]
pub struct VampireSizzleTracker {
    player_index: usize,
}

impl VampireSizzleTracker {
    pub fn new(who_am_i: usize) -> VampireSizzleTracker {
        VampireSizzleTracker { player_index: who_am_i }
    }

    pub fn is_active_and_in_game(&self, world: &dyn TrackerWorld) -> bool {
        if world.game_menu() || !world.vampire_seed() {
            return false;
        }
        world.sun_scorch_counter(self.player_index) > 0
    }
}

impl LoopCondition for VampireSizzleTracker {
    fn is_met(&mut self, world: &dyn TrackerWorld) -> bool {
        self.is_active_and_in_game(world)
    }
}

/// `ProjectileAudioTracker`: the projectile slot it was made for must still hold an active projectile of that type.
#[derive(Clone, Debug)]
pub struct ProjectileAudioTracker {
    expected_type: i32,
    expected_index: usize,
}

impl ProjectileAudioTracker {
    pub fn new(who_am_i: usize, kind: i32) -> ProjectileAudioTracker {
        ProjectileAudioTracker { expected_type: kind, expected_index: who_am_i }
    }

    pub fn is_active_and_in_game(&self, world: &dyn TrackerWorld) -> bool {
        if world.game_menu() {
            return false;
        }
        match world.projectile(self.expected_index) {
            Some(p) => p.active && p.kind == self.expected_type,
            None => false,
        }
    }
}

impl LoopCondition for ProjectileAudioTracker {
    fn is_met(&mut self, world: &dyn TrackerWorld) -> bool {
        self.is_active_and_in_game(world)
    }
}

/// `SoundInstanceGarbageCollector`: instances are tracked on play and disposed once stopped (`Program.IsFna` is
/// true in the port). Anything that creates instances (the legacy player too) calls [`track`](Self::track).
#[derive(Debug, Default)]
pub struct SoundInstanceGarbageCollector {
    active: Vec<InstanceId>,
}

impl SoundInstanceGarbageCollector {
    pub fn new() -> SoundInstanceGarbageCollector {
        SoundInstanceGarbageCollector { active: Vec::with_capacity(128) }
    }

    pub fn track(&mut self, id: InstanceId) {
        self.active.push(id);
    }

    pub fn len(&self) -> usize {
        self.active.len()
    }

    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }

    /// `Update`: dispose and forget every stopped instance, keeping the order of the rest.
    pub fn update(&mut self, backend: &mut dyn AudioBackend) {
        let mut i = 0;
        while i < self.active.len() {
            let id = self.active[i];
            if backend.state(id) == InstanceState::Stopped {
                backend.dispose(id);
                self.active.remove(i);
            } else {
                i += 1;
            }
        }
    }
}

/// `ActiveSound`: a tracked sound with a position, a volume and a pitch the owner may change (the next `update`
/// pushes them to the instance).
pub struct ActiveSound {
    pub is_global: bool,
    pub position: Vec2,
    pub volume: f32,
    pub pitch: f32,
    pub condition: Option<Box<dyn LoopCondition>>,
    /// Extension slot (mod-ready rule 5): an index into per-mod side storage, 0 = none.
    pub ext: u32,
    sound: Option<InstanceId>,
    style: StyleRef,
}

impl ActiveSound {
    pub fn style(&self) -> &StyleRef {
        &self.style
    }

    /// The backend instance.
    pub fn instance(&self) -> Option<InstanceId> {
        self.sound
    }

    pub fn is_playing(&self, backend: &dyn AudioBackend) -> bool {
        self.sound.is_some_and(|s| backend.state(s) == InstanceState::Playing)
    }

    fn blank(style: StyleRef, position: Vec2, is_global: bool) -> ActiveSound {
        ActiveSound {
            is_global,
            position,
            volume: 1.0,
            pitch: style.pitch_variance(),
            condition: None,
            ext: 0,
            sound: None,
            style,
        }
    }

    fn use_overrides(&mut self, o: SoundPlayOverrides) {
        if let Some(v) = o.volume {
            self.volume = v;
        }
    }

    /// `ActiveSound(style, position, overrides)`. `None` when the style has no sound or the backend makes no
    /// instance (C# would throw there).
    pub fn new(
        style: StyleRef,
        position: Vec2,
        overrides: SoundPlayOverrides,
        io: &mut AudioIo,
        gc: &mut SoundInstanceGarbageCollector,
    ) -> Option<ActiveSound> {
        let mut s = ActiveSound::blank(style, position, false);
        s.use_overrides(overrides);
        s.play(io, gc)?;
        Some(s)
    }

    /// `ActiveSound(style)`: global (no position, no pan, no distance).
    pub fn new_global(style: StyleRef, io: &mut AudioIo, gc: &mut SoundInstanceGarbageCollector) -> Option<ActiveSound> {
        let mut s = ActiveSound::blank(style, Vec2::ZERO, true);
        s.play(io, gc)?;
        Some(s)
    }

    /// `ActiveSound(style, position, condition, overrides)`: looped.
    pub fn new_looped(
        style: StyleRef,
        position: Vec2,
        condition: Option<Box<dyn LoopCondition>>,
        overrides: SoundPlayOverrides,
        io: &mut AudioIo,
        gc: &mut SoundInstanceGarbageCollector,
    ) -> Option<ActiveSound> {
        let mut s = ActiveSound::blank(style, position, false);
        s.use_overrides(overrides);
        s.play_looped(condition, io, gc)?;
        Some(s)
    }

    fn make_instance(&mut self, io: &mut AudioIo) -> Option<InstanceId> {
        let handle = self.style.random_sound(io.rng, io.sounds)?;
        let inst = io.backend.create(handle)?;
        self.sound = Some(inst);
        let p = io.backend.pitch(inst) + self.style.random_pitch(io.rng);
        io.backend.set_pitch(inst, p);
        self.pitch = io.backend.pitch(inst);
        Some(inst)
    }

    fn play(&mut self, io: &mut AudioIo, gc: &mut SoundInstanceGarbageCollector) -> Option<()> {
        let inst = self.make_instance(io)?;
        let v = self.determine_intended_volume(io);
        io.backend.set_volume(inst, v);
        io.backend.play(inst);
        gc.track(inst);
        self.update(io);
        Some(())
    }

    fn play_looped(
        &mut self,
        condition: Option<Box<dyn LoopCondition>>,
        io: &mut AudioIo,
        gc: &mut SoundInstanceGarbageCollector,
    ) -> Option<()> {
        let inst = self.make_instance(io)?;
        io.backend.set_looped(inst, true);
        self.condition = condition;
        io.backend.play(inst);
        gc.track(inst);
        self.update(io);
        Some(())
    }

    pub fn stop(&mut self, backend: &mut dyn AudioBackend) {
        if let Some(s) = self.sound {
            backend.stop(s, false);
        }
    }

    pub fn pause(&mut self, backend: &mut dyn AudioBackend) {
        if let Some(s) = self.sound {
            if backend.state(s) == InstanceState::Playing {
                backend.pause(s);
            }
        }
    }

    pub fn resume(&mut self, backend: &mut dyn AudioBackend) {
        if let Some(s) = self.sound {
            if backend.state(s) == InstanceState::Paused {
                backend.resume(s);
            }
        }
    }

    /// `Update`: the loop condition (false stops at once), then volume (and pan) and pitch go to the instance.
    pub fn update(&mut self, io: &mut AudioIo) {
        let Some(inst) = self.sound else { return };
        if let Some(cond) = self.condition.as_mut() {
            if !cond.is_met(io.env.world) {
                io.backend.stop(inst, true);
                return;
            }
        }
        let v = self.determine_intended_volume(io);
        io.backend.set_volume(inst, v);
        io.backend.set_pitch(inst, self.pitch);
    }

    /// `DetermineIntendedVolume`: for a positioned sound it also sets the pan (`dx / (MaxWorldViewSize.X * 0.5)`,
    /// clamped) and scales by `1 - distance / 2500` (clamped); then style volume x own volume x the setting for the
    /// sound's type, clamped to 0..1.
    fn determine_intended_volume(&self, io: &mut AudioIo) -> f32 {
        let mut num = 1.0f32;
        if !self.is_global {
            let l = &io.env.listener;
            let dx = self.position.x - l.camera_center.x;
            let dy = self.position.y - l.camera_center.y;
            if let Some(inst) = self.sound {
                io.backend.set_pan(inst, clamp(dx / (l.max_world_view_x as f32 * 0.5), -1.0, 1.0));
            }
            let len = (dx * dx + dy * dy).sqrt();
            num = clamp(1.0 - len / SOUND_ATTENUATION_DISTANCE, 0.0, 1.0);
        }
        num *= self.style.volume() * self.volume;
        let vols = &io.env.volumes;
        match self.style.sound_type() {
            SoundType::Sound => num *= vols.sound,
            SoundType::Ambient => num *= vols.ambient,
            SoundType::Music => num *= vols.music,
        }
        clamp(num, 0.0, 1.0)
    }
}
