//! What the sound engine reads from the game each tick, as caller structs (plan 70, 8h3): the camera, the three
//! volume settings, the focus pause flag, and the world facts the loop conditions read.

use crate::backend::{AudioBackend, AudioRandom, TrackableSounds};

/// `LegacySoundPlayer.SoundAttenuationDistance`.
pub const SOUND_ATTENUATION_DISTANCE: f32 = 2500.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub fn new(x: f32, y: f32) -> Vec2 {
        Vec2 { x, y }
    }
}

/// The camera and screen numbers the volume and range rules read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Listener {
    /// `Main.Camera.Center`.
    pub camera_center: Vec2,
    /// `Main.MaxWorldViewSize.X` (1920 in vanilla).
    pub max_world_view_x: i32,
    /// `Main.screenPosition`, `Main.screenWidth`, `Main.screenHeight` (the range check in `SoundPlayer.Play`).
    pub screen_position: Vec2,
    pub screen_width: i32,
    pub screen_height: i32,
}

/// `Main.soundVolume`, `Main.ambientVolume`, `Main.musicVolume`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub sound: f32,
    pub ambient: f32,
    pub music: f32,
}

impl Default for Volumes {
    fn default() -> Volumes {
        Volumes { sound: 1.0, ambient: 1.0, music: 1.0 }
    }
}

/// A projectile slot as the audio tracker sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProjectileView {
    pub active: bool,
    pub kind: i32,
}

/// The world reads of the loop conditions (`VampireSizzleTracker`, `ProjectileAudioTracker`).
pub trait TrackerWorld {
    /// `Main.gameMenu`.
    fn game_menu(&self) -> bool;
    /// `Main.vampireSeed`.
    fn vampire_seed(&self) -> bool;
    /// `Main.player[who].sunScorchCounter`.
    fn sun_scorch_counter(&self, who: usize) -> i32;
    /// `Main.projectile[index]` (None when out of range).
    fn projectile(&self, index: usize) -> Option<ProjectileView>;
}

/// Everything per tick that is not a call: listener, volumes, focus pause, dedicated-server flag, world reads.
pub struct FrameEnv<'a> {
    pub listener: Listener,
    pub volumes: Volumes,
    /// `FocusHelper.PauseSounds`.
    pub pause_sounds: bool,
    /// `Main.dedServ`.
    pub ded_serv: bool,
    pub world: &'a dyn TrackerWorld,
}

/// The call-side bundle: the backend, the caller's random stream, the trackable table and the frame values.
pub struct AudioIo<'a> {
    pub backend: &'a mut dyn AudioBackend,
    pub rng: &'a mut dyn AudioRandom,
    pub sounds: &'a dyn TrackableSounds,
    pub env: &'a FrameEnv<'a>,
}
