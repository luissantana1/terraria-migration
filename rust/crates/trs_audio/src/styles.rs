//! `SoundStyle`, `LegacySoundStyle`, `CustomSoundStyle`, `SoundPlayOverrides` (plan 70, 8h3; `Audio/SoundStyle.cs`,
//! `LegacySoundStyle.cs`, `CustomSoundStyle.cs`, `SoundPlayOverrides.cs`). The id tables of 8h0a hold the data;
//! [`LegacySoundStyle::from_entry`] builds a style from a registry row. Each C# style class owned an unseeded
//! `UnifiedRandom`; here the draws come from the caller's [`AudioRandom`] (decision f), in the same order.

use std::sync::Arc;

use crate::backend::{AudioRandom, SoundHandle, TrackableSounds};
use crate::ids::{SoundType, StyleEntry};

/// Shared style handle. C# compares styles by reference (`value.Style == style`); use [`same_style`].
pub type StyleRef = Arc<dyn SoundStyle>;

pub fn same_style(a: &StyleRef, b: &StyleRef) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

/// `Terraria.Audio.SoundStyle`.
pub trait SoundStyle {
    fn volume(&self) -> f32;
    fn pitch_variance(&self) -> f32;
    fn sound_type(&self) -> SoundType;
    fn is_trackable(&self) -> bool;
    fn max_tracked_instances(&self) -> i32;
    /// `GetRandomPitch`: `NextFloat() * variance - variance * 0.5f`.
    fn random_pitch(&self, rng: &mut dyn AudioRandom) -> f32 {
        let v = self.pitch_variance();
        rng.next_float() * v - v * 0.5
    }
    /// `GetRandomSound`.
    fn random_sound(&self, rng: &mut dyn AudioRandom, sounds: &dyn TrackableSounds) -> Option<SoundHandle>;
}

/// `Terraria.Audio.SoundPlayOverrides`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SoundPlayOverrides {
    pub volume: Option<f32>,
}

/// `LegacySoundStyle`.
#[derive(Clone, Debug, PartialEq)]
pub struct LegacySoundStyle {
    pub sound_id: i32,
    style: i32,
    pub variations: i32,
    volume: f32,
    pitch_variance: f32,
    sound_type: SoundType,
    max_tracked_instances: i32,
}

impl LegacySoundStyle {
    /// `LegacySoundStyle(soundId, style, type, maxTrackedInstances)`.
    pub fn new(sound_id: i32, style: i32, sound_type: SoundType, max_tracked_instances: i32) -> LegacySoundStyle {
        LegacySoundStyle { sound_id, style, variations: 1, volume: 1.0, pitch_variance: 0.0, sound_type, max_tracked_instances }
    }

    /// `LegacySoundStyle(soundId, style, variations, type, maxTrackedInstances)`; variations must be above 0
    /// (`Invariant.Assert`), a smaller value is raised to 1.
    pub fn with_variations(
        sound_id: i32,
        style: i32,
        variations: i32,
        sound_type: SoundType,
        max_tracked_instances: i32,
    ) -> LegacySoundStyle {
        debug_assert!(variations > 0, "Sounds should always have at least one variation");
        LegacySoundStyle { variations: variations.max(1), ..LegacySoundStyle::new(sound_id, style, sound_type, max_tracked_instances) }
    }

    /// From a registry row (8h0a).
    pub fn from_entry(e: &StyleEntry) -> LegacySoundStyle {
        LegacySoundStyle {
            sound_id: e.sound_id,
            style: e.style,
            variations: e.variations.max(1),
            volume: e.volume,
            pitch_variance: e.pitch_variance,
            sound_type: e.sound_type,
            max_tracked_instances: e.max_instances,
        }
    }

    /// The `_style` field (the first variation), without a draw.
    pub fn base_style(&self) -> i32 {
        self.style
    }

    /// The `Style` property: a random variation when there are several (one draw `Next(_style, _style + n)`).
    pub fn style(&self, rng: &mut dyn AudioRandom) -> i32 {
        if self.variations != 1 {
            rng.next_range(self.style, self.style + self.variations)
        } else {
            self.style
        }
    }

    pub fn with_volume(&self, volume: f32) -> LegacySoundStyle {
        LegacySoundStyle { volume, ..self.clone() }
    }

    /// `WithVolumePerceived`: `(float)Math.Pow(volume, 1.6609f)` (double power, cast to float).
    pub fn with_volume_perceived(&self, volume: f32) -> LegacySoundStyle {
        let e = 1.6609f32;
        LegacySoundStyle { volume: (volume as f64).powf(e as f64) as f32, ..self.clone() }
    }

    pub fn with_pitch_variance(&self, pitch_variance: f32) -> LegacySoundStyle {
        LegacySoundStyle { pitch_variance, ..self.clone() }
    }

    pub fn as_music(&self) -> LegacySoundStyle {
        LegacySoundStyle { sound_type: SoundType::Music, ..self.clone() }
    }

    pub fn as_ambient(&self) -> LegacySoundStyle {
        LegacySoundStyle { sound_type: SoundType::Ambient, ..self.clone() }
    }

    pub fn as_sound(&self) -> LegacySoundStyle {
        LegacySoundStyle { sound_type: SoundType::Sound, ..self.clone() }
    }

    /// `Includes`.
    pub fn includes(&self, sound_id: i32, style: i32) -> bool {
        self.sound_id == sound_id && style >= self.style && style < self.style + self.variations
    }
}

impl SoundStyle for LegacySoundStyle {
    fn volume(&self) -> f32 {
        self.volume
    }
    fn pitch_variance(&self) -> f32 {
        self.pitch_variance
    }
    fn sound_type(&self) -> SoundType {
        self.sound_type
    }
    /// `SoundId == 42`.
    fn is_trackable(&self) -> bool {
        self.sound_id == 42
    }
    fn max_tracked_instances(&self) -> i32 {
        self.max_tracked_instances
    }
    /// Only trackable (id 42) styles have a sound here (C# asserts otherwise); one draw for the variation.
    fn random_sound(&self, rng: &mut dyn AudioRandom, sounds: &dyn TrackableSounds) -> Option<SoundHandle> {
        if self.is_trackable() {
            sounds.trackable_sound(self.style(rng))
        } else {
            None
        }
    }
}

/// `CustomSoundStyle`: one or more sound effects picked at random, always trackable, no instance cap.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomSoundStyle {
    effects: Vec<SoundHandle>,
    volume: f32,
    pitch_variance: f32,
    sound_type: SoundType,
}

impl CustomSoundStyle {
    pub fn new(effect: SoundHandle, sound_type: SoundType, volume: f32, pitch_variance: f32) -> CustomSoundStyle {
        CustomSoundStyle { effects: vec![effect], volume, pitch_variance, sound_type }
    }

    /// `Invariant.Assert(effects.Length != 0)`: an empty list gives `None`.
    pub fn from_effects(
        effects: Vec<SoundHandle>,
        sound_type: SoundType,
        volume: f32,
        pitch_variance: f32,
    ) -> Option<CustomSoundStyle> {
        if effects.is_empty() {
            None
        } else {
            Some(CustomSoundStyle { effects, volume, pitch_variance, sound_type })
        }
    }
}

impl SoundStyle for CustomSoundStyle {
    fn volume(&self) -> f32 {
        self.volume
    }
    fn pitch_variance(&self) -> f32 {
        self.pitch_variance
    }
    fn sound_type(&self) -> SoundType {
        self.sound_type
    }
    fn is_trackable(&self) -> bool {
        true
    }
    fn max_tracked_instances(&self) -> i32 {
        0
    }
    /// `Random.Next(length)` (drawn even for one effect, as C#).
    fn random_sound(&self, rng: &mut dyn AudioRandom, _: &dyn TrackableSounds) -> Option<SoundHandle> {
        let i = rng.next_int(self.effects.len() as i32);
        self.effects.get(i as usize).copied()
    }
}

/// The arguments `SoundEngine.PlaySound(LegacySoundStyle, ...)` hands to the legacy player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegacyPlayCall {
    pub sound_id: i32,
    pub x: i32,
    pub y: i32,
    pub style: i32,
    pub volume_scale: f32,
    pub pitch_offset: f32,
}

/// `SoundEngine.PlaySound(LegacySoundStyle type, x, y, pitchOffset, volumeScale)`: the call it makes. Draw order as
/// C# evaluates the arguments: `type.Style` (variation draw) first, then `type.GetRandomPitch()`.
pub fn resolve_legacy_call(
    style: &LegacySoundStyle,
    x: i32,
    y: i32,
    pitch_offset: f32,
    volume_scale: f32,
    rng: &mut dyn AudioRandom,
) -> LegacyPlayCall {
    let s = style.style(rng);
    let pitch = pitch_offset + style.random_pitch(rng);
    LegacyPlayCall { sound_id: style.sound_id, x, y, style: s, volume_scale: style.volume * volume_scale, pitch_offset: pitch }
}
