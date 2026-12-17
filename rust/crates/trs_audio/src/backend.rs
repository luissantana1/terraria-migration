//! The small backend and caller traits the sound decisions are written against (plan 70, 8h3). Nothing here performs
//! audio: the decisions call a backend, the live wiring (8h9) implements it over the mixer, and tests use the fake.

/// A loaded sound effect (a key into the client's asset table; the asset thread loads it on first use).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SoundHandle(pub u32);

/// One playing or created instance of a sound (`SoundEffectInstance`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InstanceId(pub u32);

/// `SoundState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceState {
    Playing,
    Paused,
    Stopped,
}

/// What `SoundEffectInstance` offers the decisions: create, play, stop, pause, resume, volume, pan, pitch, loop flag,
/// state, dispose. Volume is 0..1, pan -1..1, pitch in octaves (XNA's -1..1).
pub trait AudioBackend {
    /// `SoundEffect.CreateInstance` (pitch 0, volume 1, pan 0, not looped, stopped). `None` if it cannot be made.
    fn create(&mut self, sound: SoundHandle) -> Option<InstanceId>;
    fn play(&mut self, id: InstanceId);
    /// `Stop(immediate)`.
    fn stop(&mut self, id: InstanceId, immediate: bool);
    fn pause(&mut self, id: InstanceId);
    fn resume(&mut self, id: InstanceId);
    fn set_volume(&mut self, id: InstanceId, volume: f32);
    fn set_pan(&mut self, id: InstanceId, pan: f32);
    fn set_pitch(&mut self, id: InstanceId, pitch: f32);
    fn set_looped(&mut self, id: InstanceId, looped: bool);
    fn pitch(&self, id: InstanceId) -> f32;
    fn state(&self, id: InstanceId) -> InstanceState;
    /// `Dispose`: the instance id is dead after this.
    fn dispose(&mut self, id: InstanceId);
}

/// Random draws come from the caller (decision f: one client-owned seeded stream). The styles and the legacy player
/// draw through this; the engine never owns a stream.
pub trait AudioRandom {
    /// `UnifiedRandom.Next(maxValue)`: 0 <= r < max.
    fn next_int(&mut self, max: i32) -> i32;
    /// `UnifiedRandom.Next(min, max)`: min <= r < max.
    fn next_range(&mut self, min: i32, max: i32) -> i32;
    /// `UnifiedRandom.NextFloat()`: 0 <= r < 1.
    fn next_float(&mut self) -> f32;
}

/// `SoundEngine.GetTrackableSoundByStyleId` (the legacy player owns the table; 8h4b).
pub trait TrackableSounds {
    fn trackable_sound(&self, style_id: i32) -> Option<SoundHandle>;
}

/// The legacy player's side of `SoundEngine` (`LegacySoundPlayer`, parts 8h4a-b). The engine forwards to it.
pub trait LegacySoundSink {
    /// `LegacySoundPlayer.PlaySound(type, x, y, style, volumeScale, pitchOffset)`.
    fn play_sound(&mut self, call: &crate::styles::LegacyPlayCall) -> Option<InstanceId>;
    fn stop_ambient_sounds(&mut self);
    fn reload(&mut self);
}

#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    pub enum Call {
        Create(SoundHandle, InstanceId),
        Play(InstanceId),
        Stop(InstanceId, bool),
        Pause(InstanceId),
        Resume(InstanceId),
        Volume(InstanceId, f32),
        Pan(InstanceId, f32),
        Pitch(InstanceId, f32),
        Looped(InstanceId, bool),
        Dispose(InstanceId),
    }

    #[derive(Clone, Debug)]
    pub struct Inst {
        pub sound: SoundHandle,
        pub volume: f32,
        pub pan: f32,
        pub pitch: f32,
        pub looped: bool,
        pub state: InstanceState,
        pub disposed: bool,
    }

    #[derive(Default)]
    pub struct FakeBackend {
        pub log: Vec<Call>,
        pub inst: Vec<Inst>,
    }

    impl FakeBackend {
        pub fn get(&self, id: InstanceId) -> &Inst {
            &self.inst[id.0 as usize]
        }
        /// Simulates a one-shot reaching its end.
        pub fn finish(&mut self, id: InstanceId) {
            self.inst[id.0 as usize].state = InstanceState::Stopped;
        }
    }

    impl AudioBackend for FakeBackend {
        fn create(&mut self, sound: SoundHandle) -> Option<InstanceId> {
            let id = InstanceId(self.inst.len() as u32);
            self.inst.push(Inst {
                sound,
                volume: 1.0,
                pan: 0.0,
                pitch: 0.0,
                looped: false,
                state: InstanceState::Stopped,
                disposed: false,
            });
            self.log.push(Call::Create(sound, id));
            Some(id)
        }
        fn play(&mut self, id: InstanceId) {
            self.inst[id.0 as usize].state = InstanceState::Playing;
            self.log.push(Call::Play(id));
        }
        fn stop(&mut self, id: InstanceId, immediate: bool) {
            self.inst[id.0 as usize].state = InstanceState::Stopped;
            self.log.push(Call::Stop(id, immediate));
        }
        fn pause(&mut self, id: InstanceId) {
            self.inst[id.0 as usize].state = InstanceState::Paused;
            self.log.push(Call::Pause(id));
        }
        fn resume(&mut self, id: InstanceId) {
            self.inst[id.0 as usize].state = InstanceState::Playing;
            self.log.push(Call::Resume(id));
        }
        fn set_volume(&mut self, id: InstanceId, v: f32) {
            self.inst[id.0 as usize].volume = v;
            self.log.push(Call::Volume(id, v));
        }
        fn set_pan(&mut self, id: InstanceId, v: f32) {
            self.inst[id.0 as usize].pan = v;
            self.log.push(Call::Pan(id, v));
        }
        fn set_pitch(&mut self, id: InstanceId, v: f32) {
            self.inst[id.0 as usize].pitch = v;
            self.log.push(Call::Pitch(id, v));
        }
        fn set_looped(&mut self, id: InstanceId, v: bool) {
            self.inst[id.0 as usize].looped = v;
            self.log.push(Call::Looped(id, v));
        }
        fn pitch(&self, id: InstanceId) -> f32 {
            self.inst[id.0 as usize].pitch
        }
        fn state(&self, id: InstanceId) -> InstanceState {
            self.inst[id.0 as usize].state
        }
        fn dispose(&mut self, id: InstanceId) {
            self.inst[id.0 as usize].disposed = true;
            self.log.push(Call::Dispose(id));
        }
    }

    /// A seeded stream for tests only (xorshift64*); the real stream is the client's (decision f).
    pub struct SeededRandom(pub u64);

    impl SeededRandom {
        fn step(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
    }

    impl AudioRandom for SeededRandom {
        fn next_int(&mut self, max: i32) -> i32 {
            if max <= 0 {
                0
            } else {
                ((self.step() >> 33) % max as u64) as i32
            }
        }
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            min + self.next_int(max - min)
        }
        fn next_float(&mut self) -> f32 {
            ((self.step() >> 40) as f32) / (1u32 << 24) as f32
        }
    }

    /// A trackable-sound table for tests: style id n is handle 1000 + n, for n below `limit`.
    pub struct FakeTable {
        pub limit: i32,
    }

    impl TrackableSounds for FakeTable {
        fn trackable_sound(&self, id: i32) -> Option<SoundHandle> {
            (id >= 0 && id < self.limit).then(|| SoundHandle(1000 + id as u32))
        }
    }
}
