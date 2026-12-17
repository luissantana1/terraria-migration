//! The SDL3 playback stream (plan 70, 8h9; PLATFORM_ARCHITECTURE.md section 8), behind the `audio` feature.
//!
//! 48 kHz, stereo, `f32`. SDL asks for samples whenever its device needs them; the callback hands them out from
//! 512-frame blocks that a [`BlockSource`] renders (the client's source is
//! `Mixer::render_block_with(out, |b| streams.mix_into(b))`). No SDL type leaves this module. Tests never open a device
//! (the open test is `#[ignore]` and runs on SDL's `dummy` driver: `SDL_AUDIODRIVER=dummy`, plus a hint as a fallback).
//!
//! Real-time rule: the callback allocates nothing; the block buffer is made once in [`AudioOutput::open`].

use sdl3::audio::{AudioCallback, AudioFormat, AudioSpec, AudioStream, AudioStreamWithCallback};

use crate::{err, Result};

/// The output rate the mixer is fixed at.
pub const OUTPUT_RATE: i32 = 48_000;
/// Frames per rendered block (`trs_audio::mixer::BLOCK_FRAMES`).
pub const BLOCK_FRAMES: usize = 512;
/// Samples per block: interleaved stereo.
pub const BLOCK_SAMPLES: usize = BLOCK_FRAMES * 2;

/// Fills one block of interleaved stereo `f32`. Called on SDL's audio thread.
pub trait BlockSource: Send + 'static {
    fn render(&mut self, out: &mut [f32; BLOCK_SAMPLES]);
}

impl<F: FnMut(&mut [f32; BLOCK_SAMPLES]) + Send + 'static> BlockSource for F {
    fn render(&mut self, out: &mut [f32; BLOCK_SAMPLES]) {
        self(out)
    }
}

struct Callback<S: BlockSource> {
    source: S,
    block: Box<[f32; BLOCK_SAMPLES]>,
    /// Samples of `block` already handed to SDL (`BLOCK_SAMPLES`: the block is used up).
    used: usize,
    blocks: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl<S: BlockSource> AudioCallback<f32> for Callback<S> {
    fn callback(&mut self, stream: &mut AudioStream, requested: i32) {
        let mut need = requested.max(0) as usize;
        while need > 0 {
            if self.used >= BLOCK_SAMPLES {
                self.source.render(&mut self.block);
                self.used = 0;
                self.blocks.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            let n = need.min(BLOCK_SAMPLES - self.used);
            if stream.put_data_f32(&self.block[self.used..self.used + n]).is_err() {
                return;
            }
            self.used += n;
            need -= n;
        }
    }
}

/// The open playback stream. Dropping it closes the device. Main thread only (it holds SDL handles).
pub struct AudioOutput {
    stream: AudioStreamWithCallback<Box<dyn AnyCallback>>,
    _audio: sdl3::AudioSubsystem,
    _sdl: sdl3::Sdl,
    blocks: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

/// Object-safe wrapper so [`AudioOutput`] does not carry the source type.
pub trait AnyCallback: Send + 'static {
    fn call(&mut self, stream: &mut AudioStream, requested: i32);
}

impl<S: BlockSource> AnyCallback for Callback<S> {
    fn call(&mut self, stream: &mut AudioStream, requested: i32) {
        self.callback(stream, requested)
    }
}

impl AudioCallback<f32> for Box<dyn AnyCallback> {
    fn callback(&mut self, stream: &mut AudioStream, requested: i32) {
        self.call(stream, requested)
    }
}

impl AudioOutput {
    /// Opens the default playback device as 48 kHz stereo `f32` with `source` as the callback. The stream starts paused;
    /// call [`resume`](AudioOutput::resume).
    pub fn open<S: BlockSource>(source: S) -> Result<AudioOutput> {
        let sdl = sdl3::init().map_err(err("SDL init"))?;
        let audio = sdl.audio().map_err(err("SDL audio"))?;
        let spec = AudioSpec { freq: Some(OUTPUT_RATE), channels: Some(2), format: Some(AudioFormat::f32_sys()) };
        let blocks = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let cb: Box<dyn AnyCallback> = Box::new(Callback { source, block: Box::new([0.0; BLOCK_SAMPLES]), used: BLOCK_SAMPLES, blocks: blocks.clone() });
        let stream = audio.open_playback_stream::<Box<dyn AnyCallback>, f32>(&spec, cb).map_err(err("SDL audio stream"))?;
        Ok(AudioOutput { stream, _audio: audio, _sdl: sdl, blocks })
    }

    pub fn resume(&self) -> Result<()> {
        self.stream.resume().map_err(err("resume audio"))
    }

    pub fn pause(&self) -> Result<()> {
        self.stream.pause().map_err(err("pause audio"))
    }

    /// Blocks the callback has rendered so far.
    pub fn rendered_blocks(&self) -> u64 {
        self.blocks.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The name of SDL's audio driver in use.
    pub fn driver(&self) -> &'static str {
        self._audio.current_audio_driver()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opens SDL's `dummy` driver, runs 300 ms and checks the callback rendered blocks. `#[ignore]`: it initialises SDL
    /// audio (no sound is made). Run: `cargo test --release -p trs_platform --features audio -- --ignored`.
    #[test]
    #[ignore]
    fn dummy_driver_opens_and_renders() {
        // The hint is refused when `SDL_AUDIODRIVER` is already set in the environment, which is fine.
        let _ = sdl3::hint::set("SDL_AUDIO_DRIVER", "dummy");
        let mut phase = 0.0f32;
        let out = AudioOutput::open(move |b: &mut [f32; BLOCK_SAMPLES]| {
            for f in 0..BLOCK_FRAMES {
                let s = (phase * std::f32::consts::TAU).sin() * 0.1;
                phase = (phase + 440.0 / OUTPUT_RATE as f32).fract();
                b[f * 2] = s;
                b[f * 2 + 1] = s;
            }
        })
        .expect("open on the dummy driver");
        assert_eq!(out.driver(), "dummy");
        out.resume().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(out.rendered_blocks() > 0, "no block rendered");
    }

    #[test]
    fn block_constants_match_the_mixer() {
        assert_eq!(BLOCK_SAMPLES, 1024);
        assert_eq!(OUTPUT_RATE, 48_000);
    }
}
