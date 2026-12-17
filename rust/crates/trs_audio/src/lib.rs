//! Audio for the Terraria port (plan 70, step 8h): **pure decisions and the mixer, no SDL, no device, no dependency.**
//!
//! Everything here is a function over plain data: the sound and music id tables (`ids`), and in later parts the
//! sound engine, the music track manager and the mixer. Decision code is written against a small backend trait with a
//! fake backend for tests; inputs the sim or snapshot lacks arrive as caller structs; outputs are records or commands
//! for a backend, never performed here. The SDL3 playback stream is in `trs_platform` behind the `audio` feature, and
//! tests never open an audio device.
//!
//! Mod-ready rule 1: no compile-time count is assumed outside `ids_gen.rs`; the registries are sized from content.

pub mod ambience;
pub mod focus;
pub mod ids;
pub mod legacy_player;
pub mod legacy_player_b;
pub mod backend;
pub mod decide_music;
pub mod decide_music_tow;
pub mod engine;
pub mod env;
pub mod mixer;
pub mod music_scene;
pub mod music_cue;
pub mod music_stream;
pub mod music_state;
pub mod music_system;
pub mod slots;
pub mod styles;
pub mod tracked;
pub mod update_audio;
pub mod windy_day;
pub mod xact_math;
#[cfg(test)]
mod decide_tests;
#[rustfmt::skip]
mod ids_gen;

pub use ids::{AccessMap, MusicRegistry, SoundRegistry, SoundType, StyleDef, StyleEntry};
pub use ids_gen::{
    music_id, sound_id, style, ITEM_SOUND_COUNT, NPC_DEATH_COUNT, PLAYER_VOICE_PITCH_VARIANCE, VANILLA_MUSIC_COUNT,
    VANILLA_STYLE_COUNT, VANILLA_TRACKABLE_COUNT,
};
