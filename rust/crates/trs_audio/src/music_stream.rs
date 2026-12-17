//! Music streaming (plan 70, 8h2b): per-track decode ahead of playback, a ring buffer per track, a seamless loop of
//! the whole entry, start, stop, pause, resume, a volume per track, several tracks mixed (vanilla crossfades by
//! running two or more cues at once with their own `Volume`), and the [`MusicBackend`] of `music_cue.rs` over it.
//!
//! **Pieces.**
//! - [`TrackSource`]: what a track is, `info()` and `read_frames(pos, out)` of interleaved stereo `i16`. The XWB entry
//!   plus MS-ADPCM source is `trs_assets::xact::music_source::XwbAdpcmSource` (the dependency points from `trs_assets`
//!   to this crate; `trs_audio` has none). [`MemTrackSource`] is the in-memory fake.
//! - [`MusicStreams`]: a fixed table of track slots shared by clones (`Arc`). Control calls (`load`, `play`, `stop`,
//!   `pause`, `resume`, `set_volume`) come from the client thread, [`MusicStreams::pump`] from the decoder thread (or
//!   from a test, synchronously), [`MusicStreams::mix_into`] from the audio thread.
//! - [`DecoderThread`]: the production thread around `pump`. Only the live wiring starts it; tests call `pump()`.
//! - [`StreamMusicBackend`]: the [`MusicBackend`] over it, one cue = one slot, with the cue state law of `music_cue.rs`.
//!
//! **Real-time rule.** `mix_into` allocates nothing and never blocks: a track whose ring lock is held at that moment
//! (the decoder is pushing a chunk, a control call is resetting) is skipped for this block and counted in
//! [`MusicStreams::contended_blocks`]. The ring is a plain preallocated array behind a short mutex; the decoder
//! decodes outside the lock and holds it only to copy a chunk.
//!
//! **Loop.** The decoder wraps its read position at the end of the loop region (the whole entry for the game's bank:
//! `loop_start 0`, `loop_length` = duration) and keeps filling, so the ring holds one continuous stream and the seam
//! is as continuous as the source; the resampler interpolates across it like anywhere else. A track without a loop
//! region plays to its end and becomes stopped.
//!
//! **Underrun.** A started track that finds fewer frames in its ring than the block needs plays silence for the rest
//! of the block, counts one underrun and carries on when data arrives (no panic, no error). A track that has not yet
//! reached its prebuffer (just started) is silent without counting.
//!
//! **Resampling.** The same resampler as the sound voices (decision g2, FAudio's): a 32.32 fixed-point position,
//! step `rate / 48000` rounded as `double_to_fixed`, linear interpolation by [`crate::mixer::lerp`], and a leading
//! silent frame when the step is not exactly 1.0 ([`crate::mixer::start_offset`]). Music has no pan or pitch; a
//! stereo source passes with unity gain at volume 1. The `Volume` variable is the cue's linear gain (the RPC curve
//! of `TerrariaMusic.xgs` is applied by the XACT volume math, not here), ramped linearly across each block.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

use crate::mixer::{fixed_frac, lerp, resample_step, start_offset, BLOCK_FRAMES, BLOCK_SAMPLES, FIXED_PRECISION, OUTPUT_RATE};
use crate::music_cue::{AudioError, AudioResult, AudioStopOptions, CueHandle, MusicBackend};

/// What a source says about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrackInfo {
    pub sample_rate: u32,
    /// Frames in the stream.
    pub total_frames: u64,
    /// Loop region in frames; `loop_length == 0` means no loop (the track ends).
    pub loop_start: u64,
    pub loop_length: u64,
}

impl TrackInfo {
    fn looping(&self) -> bool {
        self.loop_length > 0 && self.loop_start < self.total_frames
    }

    /// The end of the region the decoder reads before wrapping (or ending).
    fn region_end(&self) -> u64 {
        if self.looping() {
            (self.loop_start + self.loop_length).min(self.total_frames)
        } else {
            self.total_frames
        }
    }
}

/// One track's decoder. Implementations are positioned reads: `read_frames` may be asked for any `pos`.
pub trait TrackSource: Send {
    fn info(&self) -> TrackInfo;
    /// Fill `out` (interleaved stereo, `out.len() / 2` frames wanted) from frame `pos`. Returns the frames written,
    /// fewer than asked only at the end of the stream. A mono source duplicates its channel.
    fn read_frames(&mut self, pos: u64, out: &mut [i16]) -> AudioResult<usize>;
}

/// A source over stereo frames in memory (tests, short fixtures). `fail_at`: a read that reaches this frame fails
/// (a decoder error).
pub struct MemTrackSource {
    pub info: TrackInfo,
    pub data: Vec<i16>,
    pub fail_at: Option<u64>,
}

impl MemTrackSource {
    /// `data` is interleaved stereo.
    pub fn new(sample_rate: u32, data: Vec<i16>, loop_start: u64, loop_length: u64) -> MemTrackSource {
        let total = (data.len() / 2) as u64;
        MemTrackSource { info: TrackInfo { sample_rate, total_frames: total, loop_start, loop_length }, data, fail_at: None }
    }
}

impl TrackSource for MemTrackSource {
    fn info(&self) -> TrackInfo {
        self.info
    }

    fn read_frames(&mut self, pos: u64, out: &mut [i16]) -> AudioResult<usize> {
        let want = (out.len() / 2) as u64;
        if let Some(f) = self.fail_at {
            if pos + want > f {
                return Err(AudioError::new("mem source: scripted failure"));
            }
        }
        let have = self.info.total_frames.saturating_sub(pos);
        let n = want.min(have) as usize;
        let from = pos as usize * 2;
        out[..n * 2].copy_from_slice(&self.data[from..from + n * 2]);
        Ok(n)
    }
}

/// Sizes of the streaming machinery.
#[derive(Clone, Copy, Debug)]
pub struct StreamConfig {
    /// Track slots (cues alive at once). Vanilla creates one cue per music track (105) plus replacements.
    pub max_tracks: usize,
    /// Ring capacity in source frames (default 32,768: 0.74 s at 44.1 kHz).
    pub ring_frames: usize,
    /// Frames per decode step.
    pub chunk_frames: usize,
    /// Frames that must be buffered before a started track makes sound (or the stream's end).
    pub prebuffer_frames: usize,
}

impl Default for StreamConfig {
    fn default() -> StreamConfig {
        StreamConfig { max_tracks: 128, ring_frames: 32_768, chunk_frames: 2048, prebuffer_frames: 4096 }
    }
}

/// The state of a cue's track. `Created` is "never played" (neither playing nor stopped, per the cue state law).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackState {
    Created,
    Playing,
    Paused,
    Stopped,
}

const S_FREE: u8 = 0;
const S_LOADING: u8 = 1;
const S_CREATED: u8 = 2;
const S_PLAYING: u8 = 3;
const S_PAUSED: u8 = 4;
const S_STOPPED: u8 = 5;

/// A handle to a loaded track; stale once the slot is reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrackId {
    slot: u32,
    generation: u32,
}

/// The ring and the consumer's state. Interleaved stereo `i16`, `len` frames from `head`.
struct Ring {
    buf: Vec<i16>,
    cap: usize,
    head: usize,
    len: usize,
    /// Read position relative to the first buffered frame (source frames, 32.32 fixed point; -1.0 is the silent
    /// lead-in frame of a resampled stream).
    off: i64,
    /// The gain applied at the end of the previous block.
    gain: f32,
    started: bool,
    /// The decoder has pushed the last frame (a track without loop, or a failed source).
    eof: bool,
    /// Bumped by every flush; the decoder drops a chunk it decoded under an older epoch.
    epoch: u32,
}

impl Ring {
    fn empty() -> Ring {
        Ring { buf: Vec::new(), cap: 0, head: 0, len: 0, off: 0, gain: 0.0, started: false, eof: false, epoch: 0 }
    }

    fn flush(&mut self) {
        self.head = 0;
        self.len = 0;
        self.off = 0;
        self.started = false;
        self.eof = false;
        self.epoch = self.epoch.wrapping_add(1);
    }

    fn free(&self) -> usize {
        self.cap - self.len
    }

    fn push(&mut self, frames: &[i16]) {
        let n = frames.len() / 2;
        debug_assert!(n <= self.free());
        let mut at = (self.head + self.len) % self.cap;
        for f in 0..n {
            self.buf[at * 2] = frames[f * 2];
            self.buf[at * 2 + 1] = frames[f * 2 + 1];
            at += 1;
            if at == self.cap {
                at = 0;
            }
        }
        self.len += n;
    }

    #[inline]
    fn frame(&self, i: usize) -> (f32, f32) {
        const K: f32 = 1.0 / 32768.0;
        let at = (self.head + i) % self.cap;
        (self.buf[at * 2] as f32 * K, self.buf[at * 2 + 1] as f32 * K)
    }
}

struct Decoder {
    source: Box<dyn TrackSource>,
    info: TrackInfo,
    /// The next frame to read from the source.
    pos: u64,
    eof: bool,
    epoch: u32,
    scratch: Vec<i16>,
}

impl Decoder {
    fn reset(&mut self, epoch: u32) {
        self.pos = 0;
        self.eof = false;
        self.epoch = epoch;
    }

    /// Decode `n` frames into `scratch`, wrapping at the loop end. Returns (frames, failed).
    fn decode(&mut self, n: usize) -> (usize, bool) {
        let mut done = 0usize;
        let mut failed = false;
        let looping = self.info.looping();
        let end = self.info.region_end();
        while done < n && !self.eof {
            if self.pos >= end {
                if looping && end > self.info.loop_start {
                    self.pos = self.info.loop_start;
                } else {
                    self.eof = true;
                    break;
                }
            }
            let want = (n - done).min((end - self.pos) as usize);
            match self.source.read_frames(self.pos, &mut self.scratch[done * 2..(done + want) * 2]) {
                Ok(got) => {
                    self.pos += got as u64;
                    done += got;
                    if got < want {
                        // A source that ends early: treat like a failure so a loop cannot spin.
                        failed = true;
                        self.eof = true;
                    }
                }
                Err(_) => {
                    failed = true;
                    self.eof = true;
                }
            }
            if !looping && self.pos >= end {
                self.eof = true;
            }
        }
        (done, failed)
    }
}

struct Track {
    state: AtomicU8,
    generation: AtomicU32,
    /// `f32` bits.
    volume: AtomicU32,
    underruns: AtomicU64,
    decode_errors: AtomicU64,
    sample_rate: AtomicU32,
    decoder: Mutex<Option<Decoder>>,
    ring: Mutex<Ring>,
}

struct Shared {
    config: StreamConfig,
    tracks: Box<[Track]>,
    contended: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The streaming music engine. Cheap to clone: every clone is the same table.
#[derive(Clone)]
pub struct MusicStreams(Arc<Shared>);

impl MusicStreams {
    pub fn new(config: StreamConfig) -> MusicStreams {
        let tracks = (0..config.max_tracks)
            .map(|_| Track {
                state: AtomicU8::new(S_FREE),
                generation: AtomicU32::new(0),
                volume: AtomicU32::new(1.0f32.to_bits()),
                underruns: AtomicU64::new(0),
                decode_errors: AtomicU64::new(0),
                sample_rate: AtomicU32::new(0),
                decoder: Mutex::new(None),
                ring: Mutex::new(Ring::empty()),
            })
            .collect();
        MusicStreams(Arc::new(Shared { config, tracks, contended: AtomicU64::new(0) }))
    }

    pub fn config(&self) -> StreamConfig {
        self.0.config
    }

    fn track(&self, id: TrackId) -> Option<&Track> {
        let t = self.0.tracks.get(id.slot as usize)?;
        if t.generation.load(Ordering::Acquire) == id.generation && t.state.load(Ordering::Acquire) >= S_CREATED {
            Some(t)
        } else {
            None
        }
    }

    /// Takes a free slot for `source` (state `Created`: never played). `None` when every slot is in use.
    pub fn load(&self, source: Box<dyn TrackSource>) -> Option<TrackId> {
        let info = source.info();
        for (i, t) in self.0.tracks.iter().enumerate() {
            if t.state.compare_exchange(S_FREE, S_LOADING, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                let scratch = vec![0i16; self.0.config.chunk_frames * 2];
                *lock(&t.decoder) = Some(Decoder { source, info, pos: 0, eof: false, epoch: 0, scratch });
                *lock(&t.ring) = Ring::empty();
                t.volume.store(1.0f32.to_bits(), Ordering::Relaxed);
                t.underruns.store(0, Ordering::Relaxed);
                t.decode_errors.store(0, Ordering::Relaxed);
                t.sample_rate.store(info.sample_rate, Ordering::Relaxed);
                let g = t.generation.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
                t.state.store(S_CREATED, Ordering::Release);
                return Some(TrackId { slot: i as u32, generation: g });
            }
        }
        None
    }

    /// Frees the slot (the ring and the source are dropped here, on the control thread).
    pub fn unload(&self, id: TrackId) {
        let Some(t) = self.track(id) else { return };
        t.state.store(S_LOADING, Ordering::Release);
        *lock(&t.decoder) = None;
        *lock(&t.ring) = Ring::empty();
        t.state.store(S_FREE, Ordering::Release);
    }

    pub fn state(&self, id: TrackId) -> Option<TrackState> {
        let t = self.track(id)?;
        Some(match t.state.load(Ordering::Acquire) {
            S_CREATED => TrackState::Created,
            S_PLAYING => TrackState::Playing,
            S_PAUSED => TrackState::Paused,
            _ => TrackState::Stopped,
        })
    }

    /// Starts a created track, restarts a stopped one from the beginning, resumes a paused one; a playing one is
    /// left alone. False for a stale id.
    pub fn play(&self, id: TrackId) -> bool {
        let Some(t) = self.track(id) else { return false };
        match t.state.load(Ordering::Acquire) {
            S_CREATED | S_STOPPED => {
                let mut r = lock(&t.ring);
                if r.cap == 0 {
                    let cap = self.0.config.ring_frames.max(2);
                    *r = Ring { buf: vec![0i16; cap * 2], cap, ..Ring::empty() };
                } else {
                    r.flush();
                }
                r.gain = f32::from_bits(t.volume.load(Ordering::Relaxed));
                t.state.store(S_PLAYING, Ordering::Release);
            }
            S_PAUSED => t.state.store(S_PLAYING, Ordering::Release),
            _ => {}
        }
        true
    }

    /// Stops the track and drops its buffered audio; a later `play` starts from the beginning. `AsAuthored` is the
    /// same as `Immediate` for the game's bank: `FACTCue_Stop` stops at once unless the cue has a fade-out or a
    /// release-time RPC, and the bank's cues have neither (checked in `trs_assets` `xsb.rs` tests; FAudio `FACT.c`).
    pub fn stop(&self, id: TrackId) -> bool {
        let Some(t) = self.track(id) else { return false };
        t.state.store(S_STOPPED, Ordering::Release);
        lock(&t.ring).flush();
        true
    }

    pub fn pause(&self, id: TrackId) -> bool {
        let Some(t) = self.track(id) else { return false };
        let _ = t.state.compare_exchange(S_PLAYING, S_PAUSED, Ordering::AcqRel, Ordering::Acquire);
        true
    }

    pub fn resume(&self, id: TrackId) -> bool {
        let Some(t) = self.track(id) else { return false };
        let _ = t.state.compare_exchange(S_PAUSED, S_PLAYING, Ordering::AcqRel, Ordering::Acquire);
        true
    }

    /// The per-track gain (linear, clamped to 0 or above; NaN is silence).
    pub fn set_volume(&self, id: TrackId, volume: f32) -> bool {
        let Some(t) = self.track(id) else { return false };
        let v = if volume.is_nan() { 0.0 } else { volume.max(0.0) };
        t.volume.store(v.to_bits(), Ordering::Relaxed);
        true
    }

    pub fn volume(&self, id: TrackId) -> Option<f32> {
        self.track(id).map(|t| f32::from_bits(t.volume.load(Ordering::Relaxed)))
    }

    /// Underruns of this track since it was loaded.
    pub fn underruns(&self, id: TrackId) -> Option<u64> {
        self.track(id).map(|t| t.underruns.load(Ordering::Relaxed))
    }

    /// Decoder failures of this track (the track then ends: its buffered audio plays out, then it is stopped).
    pub fn decode_errors(&self, id: TrackId) -> Option<u64> {
        self.track(id).map(|t| t.decode_errors.load(Ordering::Relaxed))
    }

    /// Blocks in which a track was skipped because its ring lock was busy.
    pub fn contended_blocks(&self) -> u64 {
        self.0.contended.load(Ordering::Relaxed)
    }

    /// Frames buffered ahead for the track (tests, diagnostics).
    pub fn buffered_frames(&self, id: TrackId) -> Option<usize> {
        self.track(id).map(|t| lock(&t.ring).len)
    }

    /// Fill the ring of every playing or paused track; returns the frames decoded. The decoder thread calls this in a
    /// loop; tests call it directly. Never takes the lock the audio thread needs for longer than one chunk copy.
    pub fn pump(&self) -> usize {
        let mut total = 0;
        for t in self.0.tracks.iter() {
            let s = t.state.load(Ordering::Acquire);
            if s == S_PLAYING || s == S_PAUSED {
                total += self.fill(t);
            }
        }
        total
    }

    fn fill(&self, t: &Track) -> usize {
        let mut guard = lock(&t.decoder);
        let Some(d) = guard.as_mut() else { return 0 };
        let mut total = 0;
        loop {
            let (free, epoch) = {
                let r = lock(&t.ring);
                (r.free(), r.epoch)
            };
            if epoch != d.epoch {
                d.reset(epoch);
            }
            if d.eof || free == 0 {
                break;
            }
            let n = free.min(self.0.config.chunk_frames);
            let (got, failed) = d.decode(n);
            if failed {
                t.decode_errors.fetch_add(1, Ordering::Relaxed);
            }
            let mut r = lock(&t.ring);
            if r.epoch != d.epoch {
                continue; // flushed while decoding: the chunk is from the old stream
            }
            r.push(&d.scratch[..got * 2]);
            if d.eof {
                r.eof = true;
            }
            total += got;
        }
        total
    }

    /// Adds every playing track to `out` (interleaved stereo at 48 kHz, one block). No allocation, no blocking.
    pub fn mix_into(&self, out: &mut [f32; BLOCK_SAMPLES]) {
        let prebuffer = self.0.config.prebuffer_frames;
        for t in self.0.tracks.iter() {
            if t.state.load(Ordering::Acquire) != S_PLAYING {
                continue;
            }
            let mut r = match t.ring.try_lock() {
                Ok(g) => g,
                Err(TryLockError::Poisoned(e)) => e.into_inner(),
                Err(TryLockError::WouldBlock) => {
                    self.0.contended.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
            };
            if r.cap == 0 {
                continue;
            }
            let target = f32::from_bits(t.volume.load(Ordering::Relaxed));
            if mix_track(&mut r, t.sample_rate.load(Ordering::Relaxed), target, prebuffer, &t.underruns, out) {
                // Played to the end: the cue is stopped (vanilla `IsStopped`).
                let _ = t.state.compare_exchange(S_PLAYING, S_STOPPED, Ordering::AcqRel, Ordering::Acquire);
            }
        }
    }

    /// Zeroes `out` and mixes the music into it (a standalone render; the live path is
    /// [`crate::mixer::Mixer::render_block_with`]).
    pub fn render_block(&self, out: &mut [f32; BLOCK_SAMPLES]) {
        out.fill(0.0);
        self.mix_into(out);
    }
}

/// Mixes one block of one track. Returns true when the stream ended inside the block.
fn mix_track(r: &mut Ring, rate: u32, target: f32, prebuffer: usize, underruns: &AtomicU64, out: &mut [f32; BLOCK_SAMPLES]) -> bool {
    let step = resample_step(1.0, rate, OUTPUT_RATE);
    if !r.started {
        if r.len >= prebuffer.min(r.cap) || r.eof {
            r.started = true;
            r.off = start_offset(step);
        } else {
            return false;
        }
    }
    let step = step as i64;
    let dg = (target - r.gain) / BLOCK_FRAMES as f32;
    let mut g = r.gain;
    let mut ended = false;
    let mut starved = false;
    let mut off = r.off;
    let len = r.len as i64;
    for f in 0..BLOCK_FRAMES {
        let i = off >> FIXED_PRECISION;
        if i + 1 >= len {
            if r.eof && i < len {
                // The last frame at the end of the stream: interpolate towards silence, as the mixer does.
            } else if r.eof {
                ended = true;
                break;
            } else {
                starved = true;
                break;
            }
        }
        // Frame -1 is the silent lead-in.
        let (al, ar) = if i < 0 { (0.0, 0.0) } else { r.frame(i as usize) };
        let (bl, br) = if i + 1 < len { r.frame((i + 1) as usize) } else { (0.0, 0.0) };
        let fr = fixed_frac(off);
        g += dg;
        out[f * 2] += lerp(al, bl, fr) * g;
        out[f * 2 + 1] += lerp(ar, br, fr) * g;
        off += step;
    }
    r.gain = target;
    // Drop what the read position has passed.
    let used = ((off >> FIXED_PRECISION).max(0) as usize).min(r.len);
    r.head = (r.head + used) % r.cap;
    r.len -= used;
    r.off = off - ((used as i64) << FIXED_PRECISION);
    if starved {
        underruns.fetch_add(1, Ordering::Relaxed);
    }
    if r.eof && r.len == 0 {
        ended = true;
    }
    ended
}

/// The production decoder thread: calls [`MusicStreams::pump`] until dropped, sleeping `idle` when nothing was
/// decoded. Started only by the live wiring.
pub struct DecoderThread {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl DecoderThread {
    pub fn spawn(streams: MusicStreams, idle: std::time::Duration) -> std::io::Result<DecoderThread> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = std::thread::Builder::new().name("music-decoder".into()).spawn(move || {
            while !flag.load(Ordering::Relaxed) {
                if streams.pump() == 0 {
                    std::thread::sleep(idle);
                }
            }
        })?;
        Ok(DecoderThread { stop, handle: Some(handle) })
    }
}

impl Drop for DecoderThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// Makes the source of a cue by its sound-bank name (`Music_1`..): the live wiring maps the name to a wave bank entry.
pub type CueSourceFactory = Box<dyn FnMut(&str) -> AudioResult<Box<dyn TrackSource>> + Send>;

/// The [`MusicBackend`] over [`MusicStreams`]. Cue state law (see `music_cue.rs`): a paused cue still counts as
/// playing; a created cue is neither playing nor stopped; a track that played to its end is stopped.
pub struct StreamMusicBackend {
    streams: MusicStreams,
    factory: CueSourceFactory,
    cues: Vec<Option<TrackId>>,
    free: Vec<u32>,
    /// When no decoder thread runs, `update_engine` pumps synchronously.
    threaded: bool,
    prepared: bool,
    /// The cue volume law of the sound bank and engine settings (`trs_assets::xact::cue_volume_law`). `None`: no
    /// settings loaded; `Volume` is then a plain linear gain (tests, and a missing `TerrariaMusic.xgs`).
    law: Option<crate::xact_math::CueVolumeLaw>,
}

impl StreamMusicBackend {
    pub fn new(streams: MusicStreams, factory: CueSourceFactory) -> StreamMusicBackend {
        StreamMusicBackend { streams, factory, cues: Vec::new(), free: Vec::new(), threaded: false, prepared: true, law: None }
    }

    /// Installs the XACT volume law: a new cue then starts at the gain of the variable's initial value, and
    /// `Cue.SetVariable` clamps, maps `Volume` through the RPC curve and treats unknown or read-only names as FNA and
    /// FACT do (see [`crate::xact_math`]).
    pub fn set_volume_law(&mut self, law: Option<crate::xact_math::CueVolumeLaw>) {
        self.law = law;
    }

    /// Call when a [`DecoderThread`] is running: `update_engine` then no longer pumps.
    pub fn set_threaded(&mut self, threaded: bool) {
        self.threaded = threaded;
    }

    /// `WaveBank.IsPrepared` (true once the bank is opened; the live wiring sets it).
    pub fn set_prepared(&mut self, prepared: bool) {
        self.prepared = prepared;
    }

    pub fn streams(&self) -> &MusicStreams {
        &self.streams
    }

    fn id(&self, cue: CueHandle) -> AudioResult<TrackId> {
        self.cues.get(cue.0 as usize).copied().flatten().ok_or_else(AudioError::index)
    }

    fn state(&self, cue: CueHandle) -> Option<TrackState> {
        let id = self.cues.get(cue.0 as usize).copied().flatten()?;
        self.streams.state(id)
    }
}

impl MusicBackend for StreamMusicBackend {
    fn is_prepared(&self) -> bool {
        self.prepared
    }

    fn get_cue(&mut self, name: &str) -> AudioResult<CueHandle> {
        let source = (self.factory)(name)?;
        let id = self.streams.load(source).ok_or_else(|| AudioError::new("music: no free track slot"))?;
        if let Some(law) = &self.law {
            self.streams.set_volume(id, law.initial_gain());
        }
        let h = match self.free.pop() {
            Some(h) => {
                self.cues[h as usize] = Some(id);
                h
            }
            None => {
                self.cues.push(Some(id));
                (self.cues.len() - 1) as u32
            }
        };
        Ok(CueHandle(h))
    }

    fn release_cue(&mut self, cue: CueHandle) {
        if let Some(slot) = self.cues.get_mut(cue.0 as usize) {
            if let Some(id) = slot.take() {
                self.streams.unload(id);
                self.free.push(cue.0);
            }
        }
    }

    fn cue_is_prepared(&self, cue: CueHandle) -> bool {
        self.prepared && self.state(cue).is_some()
    }

    fn is_playing(&self, cue: CueHandle) -> bool {
        matches!(self.state(cue), Some(TrackState::Playing | TrackState::Paused))
    }

    fn is_stopped(&self, cue: CueHandle) -> bool {
        self.state(cue) == Some(TrackState::Stopped)
    }

    fn is_paused(&self, cue: CueHandle) -> bool {
        self.state(cue) == Some(TrackState::Paused)
    }

    fn play(&mut self, cue: CueHandle) -> AudioResult {
        let id = self.id(cue)?;
        // `FACTCue_Play` only starts a cue that is merely prepared: on a playing (or paused: the PLAYING flag stays),
        // stopping or stopped cue it returns FACTENGINE_E_INVALIDUSAGE, which FNA's `Cue.Play` ignores. A stopped cue
        // therefore stays stopped until the track fetches a new one (`Reuse`).
        if self.streams.state(id) == Some(TrackState::Created) {
            self.streams.play(id);
        }
        Ok(())
    }

    fn stop(&mut self, cue: CueHandle, _options: AudioStopOptions) -> AudioResult {
        let id = self.id(cue)?;
        self.streams.stop(id);
        Ok(())
    }

    fn pause(&mut self, cue: CueHandle) -> AudioResult {
        let id = self.id(cue)?;
        self.streams.pause(id);
        Ok(())
    }

    fn resume(&mut self, cue: CueHandle) -> AudioResult {
        let id = self.id(cue)?;
        self.streams.resume(id);
        Ok(())
    }

    fn set_variable(&mut self, cue: CueHandle, name: &str, value: f32) -> AudioResult {
        use crate::xact_math::SetVariable;
        let id = self.id(cue)?;
        if let Some(law) = &self.law {
            // FNA `Cue.SetVariable`: an unknown name throws IndexOutOfRangeException; a variable the host may not set is
            // an error code from FACT that FNA ignores.
            return match law.set_variable(name, value) {
                SetVariable::Unknown => Err(AudioError::new("System.IndexOutOfRangeException: The specified variable index is invalid.")),
                SetVariable::Ignored => Ok(()),
                SetVariable::Set { gain, .. } => {
                    if !gain.is_nan() {
                        self.streams.set_volume(id, gain);
                    }
                    Ok(())
                }
            };
        }
        if name != "Volume" {
            return Err(AudioError::new("System.IndexOutOfRangeException: The specified variable index is invalid."));
        }
        self.streams.set_volume(id, value);
        Ok(())
    }

    fn update_engine(&mut self) -> AudioResult {
        if !self.threaded {
            self.streams.pump();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixer::tests::events;
    use crate::mixer::{Mixer, Sample, VoiceParams};
    use crate::music_cue::{CueAudioTrack, IAudioTrack};
    use std::sync::Mutex as StdMutex;

    const CFG: StreamConfig = StreamConfig { max_tracks: 8, ring_frames: 4096, chunk_frames: 512, prebuffer_frames: 1024 };

    fn streams() -> MusicStreams {
        MusicStreams::new(CFG)
    }

    /// Stereo frames with L = k * 3 and R = -k (k wraps at 9000 so it fits i16).
    fn ramp(frames: usize) -> Vec<i16> {
        let mut v = Vec::new();
        for k in 0..frames {
            v.push(((k * 3) % 27000) as i16);
            v.push(-((k % 9000) as i16));
        }
        v
    }

    fn render(m: &MusicStreams, blocks: usize) -> Vec<f32> {
        let mut all = Vec::new();
        let mut b = [0.0f32; BLOCK_SAMPLES];
        for _ in 0..blocks {
            m.render_block(&mut b);
            all.extend_from_slice(&b);
        }
        all
    }

    #[test]
    fn loop_seam_is_sample_continuous() {
        // 48 kHz source: step 1, so every output frame is exactly source frame k % 1000, across many seams.
        let m = streams();
        let id = m.load(Box::new(MemTrackSource::new(48_000, ramp(1000), 0, 1000))).unwrap();
        m.play(id);
        let mut got = Vec::new();
        for _ in 0..12 {
            m.pump();
            got.extend(render(&m, 1));
        }
        assert_eq!(m.underruns(id), Some(0));
        let src = ramp(1000);
        for (k, f) in got.chunks(2).enumerate() {
            let s = k % 1000;
            assert!((f[0] - src[s * 2] as f32 / 32768.0).abs() < 1e-6, "frame {k} L");
            assert!((f[1] - src[s * 2 + 1] as f32 / 32768.0).abs() < 1e-6, "frame {k} R");
        }
        assert!(got.len() / 2 > 5 * 1000);
    }

    #[test]
    fn loop_seam_resampled_stays_on_the_waveform() {
        // 44.1 kHz source of 5 sine periods in 1000 frames: the resampled output follows the ideal sine across seams.
        let frames = 1000usize;
        let mut d = Vec::new();
        for k in 0..frames {
            let s = (2.0 * std::f64::consts::PI * k as f64 / 200.0).sin();
            d.push((s * 20000.0) as i16);
            d.push((s * 20000.0) as i16);
        }
        let m = streams();
        let id = m.load(Box::new(MemTrackSource::new(44_100, d, 0, 1000))).unwrap();
        m.play(id);
        let mut got = Vec::new();
        for _ in 0..30 {
            m.pump();
            got.extend(render(&m, 1));
        }
        assert_eq!(m.underruns(id), Some(0));
        let step = 44_100.0 / 48_000.0;
        for (k, f) in got.chunks(2).enumerate().skip(2) {
            // FAudio's silent lead-in frame delays a resampled stream by one source frame.
            let t = k as f64 * step - 1.0;
            let ideal = (2.0 * std::f64::consts::PI * t / 200.0).sin() * 20000.0 / 32768.0;
            assert!((f[0] as f64 - ideal).abs() < 6e-4, "frame {k}: {} vs {ideal}", f[0]);
        }
        assert!(got.len() as f64 / 2.0 * step > 3.0 * frames as f64, "crossed at least three seams");
    }

    #[test]
    fn loop_region_with_an_intro() {
        // Frames 0..100 are an intro, the loop is 100..400.
        let m = streams();
        let id = m.load(Box::new(MemTrackSource::new(48_000, ramp(500), 100, 300))).unwrap();
        m.play(id);
        let mut got = Vec::new();
        for _ in 0..4 {
            m.pump();
            got.extend(render(&m, 1));
        }
        let src = ramp(500);
        for (k, f) in got.chunks(2).enumerate() {
            let s = if k < 400 { k } else { 100 + (k - 100) % 300 };
            assert!((f[0] - src[s * 2] as f32 / 32768.0).abs() < 1e-6, "frame {k}");
        }
    }

    #[test]
    fn no_loop_plays_to_the_end_and_stops() {
        let m = streams();
        let id = m.load(Box::new(MemTrackSource::new(48_000, ramp(700), 0, 0))).unwrap();
        assert_eq!(m.state(id), Some(TrackState::Created));
        m.play(id);
        m.pump();
        let got = render(&m, 2);
        // 700 frames played (prebuffer is met because the stream ended), then silence.
        assert!(got[1398].abs() > 0.0 || got[1399].abs() > 0.0);
        assert!(got[1400..].iter().all(|&x| x == 0.0));
        assert_eq!(m.state(id), Some(TrackState::Stopped));
        assert_eq!(m.underruns(id), Some(0));
    }

    #[test]
    fn pause_and_resume_keep_the_position() {
        let m = streams();
        let id = m.load(Box::new(MemTrackSource::new(48_000, ramp(2000), 0, 2000))).unwrap();
        m.play(id);
        m.pump();
        let a = render(&m, 1);
        m.pause(id);
        assert_eq!(m.state(id), Some(TrackState::Paused));
        m.pump(); // a paused track keeps buffering
        let silent = render(&m, 2);
        assert!(silent.iter().all(|&x| x == 0.0));
        m.resume(id);
        m.pump();
        let b = render(&m, 1);
        let src = ramp(2000);
        // a is frames 0..512, b is frames 512..1024.
        for (k, f) in a.chunks(2).enumerate() {
            assert!((f[0] - src[k * 2] as f32 / 32768.0).abs() < 1e-6, "first block frame {k}");
        }
        for (k, f) in b.chunks(2).enumerate() {
            assert!((f[0] - src[(512 + k) * 2] as f32 / 32768.0).abs() < 1e-6, "frame {k}");
        }
        assert_eq!(m.underruns(id), Some(0));
    }

    #[test]
    fn stop_restarts_from_the_beginning() {
        let m = streams();
        let id = m.load(Box::new(MemTrackSource::new(48_000, ramp(3000), 0, 3000))).unwrap();
        m.play(id);
        m.pump();
        render(&m, 2);
        m.stop(id);
        assert_eq!(m.state(id), Some(TrackState::Stopped));
        assert_eq!(m.buffered_frames(id), Some(0));
        assert!(render(&m, 1).iter().all(|&x| x == 0.0));
        m.play(id);
        m.pump();
        let again = render(&m, 1);
        let src = ramp(3000);
        for (k, f) in again.chunks(2).enumerate() {
            assert!((f[0] - src[k * 2] as f32 / 32768.0).abs() < 1e-6, "frame {k}");
        }
    }

    fn constant(v: i16, frames: usize) -> Vec<i16> {
        vec![v; frames * 2]
    }

    #[test]
    fn two_tracks_crossfade() {
        let m = streams();
        let a = m.load(Box::new(MemTrackSource::new(48_000, constant(16384, 1000), 0, 1000))).unwrap();
        let b = m.load(Box::new(MemTrackSource::new(48_000, constant(8192, 1000), 0, 1000))).unwrap();
        m.set_volume(a, 0.25);
        m.set_volume(b, 0.75);
        m.play(a);
        m.play(b);
        m.pump();
        // Steady state: 0.5 * 0.25 + 0.25 * 0.75 = 0.3125 (after the first block's ramp from the start gain).
        let first = render(&m, 2);
        let steady = &first[BLOCK_SAMPLES..];
        assert!(steady.iter().all(|&x| (x - 0.3125).abs() < 1e-5));
        // Crossfade: A to 0, B to 1 over one block; the sum moves linearly from 0.3125 to 0.25.
        m.set_volume(a, 0.0);
        m.set_volume(b, 1.0);
        m.pump();
        let blk = render(&m, 1);
        assert!((blk[0] - 0.3125).abs() < 2e-3);
        assert!((blk[BLOCK_SAMPLES - 2] - 0.25).abs() < 1e-5);
        for w in blk.chunks(2).collect::<Vec<_>>().windows(2) {
            // The sum falls monotonically (A loses 0.5/512 per frame, B gains 0.25/512).
            assert!(w[1][0] <= w[0][0] + 1e-7);
        }
        let after = render(&m, 1);
        assert!(after.iter().all(|&x| (x - 0.25).abs() < 1e-5));
        assert_eq!(m.underruns(a), Some(0));
    }

    #[test]
    fn underrun_is_silence_and_a_counter() {
        let m = streams();
        let id = m.load(Box::new(MemTrackSource::new(48_000, constant(10000, 100_000), 0, 100_000))).unwrap();
        m.play(id);
        // Before any data the track is prebuffering: silence, no underrun.
        assert!(render(&m, 2).iter().all(|&x| x == 0.0));
        assert_eq!(m.underruns(id), Some(0));
        m.pump(); // fills the 4096-frame ring
        let got = render(&m, 10); // 5120 frames wanted, 4095 available (interpolation needs the next frame)
        let played = got.chunks(2).take_while(|f| f[0] != 0.0).count();
        assert!(played > 4000 && played < 4097, "played {played}");
        assert!(got[played * 2..].iter().all(|&x| x == 0.0));
        assert!(m.underruns(id).unwrap() >= 1);
        // Data arrives again: the track carries on.
        m.pump();
        assert!(render(&m, 1).iter().any(|&x| x != 0.0));
    }

    #[test]
    fn decoder_failure_ends_the_track_after_its_buffer() {
        let m = streams();
        let mut s = MemTrackSource::new(48_000, constant(5000, 3000), 0, 3000);
        s.fail_at = Some(1500);
        let id = m.load(Box::new(s)).unwrap();
        m.play(id);
        m.pump();
        assert_eq!(m.decode_errors(id), Some(1));
        let got = render(&m, 6);
        assert!(got.chunks(2).filter(|f| f[0] != 0.0).count() > 900);
        assert_eq!(m.state(id), Some(TrackState::Stopped));
    }

    #[test]
    fn render_does_not_allocate() {
        let m = streams();
        let mut ids = Vec::new();
        for i in 0..4 {
            let id = m.load(Box::new(MemTrackSource::new(44_100, ramp(1500 + i * 100), 0, 1500 + i as u64 * 100))).unwrap();
            m.set_volume(id, 0.2 + i as f32 * 0.1);
            m.play(id);
            ids.push(id);
        }
        let mut out = [0.0f32; BLOCK_SAMPLES];
        m.pump();
        // The pump (decode into preallocated scratch and ring) and the render both stay off the allocator.
        let before = events();
        for n in 0..200 {
            m.mix_into(&mut out);
            if n % 10 == 9 {
                m.pump();
            }
        }
        assert_eq!(events() - before, 0, "pump or mix_into allocated");
        let _ = ids;
    }

    #[test]
    fn mixer_with_music_sums_before_the_clip() {
        let mut mixer = Mixer::new();
        let m = streams();
        let id = m.load(Box::new(MemTrackSource::new(48_000, constant(16384, 1000), 0, 1000))).unwrap();
        m.play(id);
        m.pump();
        let mut out = [0.0f32; BLOCK_SAMPLES];
        mixer.render_block_with(&mut out, |b| m.mix_into(b));
        assert!(out.iter().all(|&x| (x - 0.5).abs() < 1e-6));
        // A voice and the music add.
        let s = Sample { data: vec![8192i16; 4000].into(), channels: 1, sample_rate: 48_000, loop_start: 0, loop_length: 0 };
        mixer.start(1, 0, &s, VoiceParams { volume: 1.0, pan: 0.0, pitch: 0.0, looped: true });
        mixer.render_block_with(&mut out, |b| m.mix_into(b));
        assert!(out[1000] > 0.5);
    }

    fn backend() -> StreamMusicBackend {
        let names = Arc::new(StdMutex::new(Vec::<String>::new()));
        let n2 = names.clone();
        StreamMusicBackend::new(
            streams(),
            Box::new(move |name| {
                n2.lock().unwrap().push(name.to_string());
                if name == "missing" {
                    return Err(AudioError::new("no such cue"));
                }
                Ok(Box::new(MemTrackSource::new(48_000, constant(1000, 2000), 0, 2000)) as Box<dyn TrackSource>)
            }),
        )
    }

    #[test]
    fn cue_state_law() {
        let mut b = backend();
        let c = b.get_cue("Music_1").unwrap();
        // A new cue is neither playing nor stopped.
        assert!(!b.is_playing(c) && !b.is_stopped(c) && !b.is_paused(c));
        assert!(b.cue_is_prepared(c) && b.is_prepared());
        b.play(c).unwrap();
        assert!(b.is_playing(c) && !b.is_stopped(c));
        b.pause(c).unwrap();
        // A paused cue still counts as playing.
        assert!(b.is_playing(c) && b.is_paused(c));
        b.resume(c).unwrap();
        assert!(b.is_playing(c) && !b.is_paused(c));
        b.stop(c, AudioStopOptions::AsAuthored).unwrap();
        assert!(!b.is_playing(c) && b.is_stopped(c));
        // FACT ignores Play on a stopped cue (and on a playing or paused one).
        b.play(c).unwrap();
        assert!(!b.is_playing(c) && b.is_stopped(c));
        b.release_cue(c);
        assert!(b.play(c).is_err());
        assert!(b.get_cue("missing").is_err());
    }

    #[test]
    fn backend_volume_and_update_engine_pump() {
        let mut b = backend();
        let c = b.get_cue("Music_2").unwrap();
        b.set_variable(c, "Volume", 0.5).unwrap();
        assert!(b.set_variable(c, "Pitch", 1.0).is_err());
        b.play(c).unwrap();
        assert_eq!(b.streams().buffered_frames(b.id(c).unwrap()), Some(0));
        b.update_engine().unwrap();
        assert!(b.streams().buffered_frames(b.id(c).unwrap()).unwrap() >= 2000);
        let mut out = [0.0f32; BLOCK_SAMPLES];
        b.streams().render_block(&mut out);
        let want = 1000.0 / 32768.0 * 0.5;
        assert!(out[BLOCK_SAMPLES - 2] > 0.0 && (out[BLOCK_SAMPLES - 2] - want).abs() < 1e-6);
        // Released slots are reused.
        b.release_cue(c);
        let c2 = b.get_cue("Music_3").unwrap();
        assert_eq!(c, c2);
    }

    #[test]
    fn backend_with_the_xact_volume_law() {
        use crate::xact_math::{CueVolumeLaw, RpcCurve, RpcPoint, RpcPointType, XactVariable};
        let mut b = backend();
        b.set_volume_law(Some(CueVolumeLaw {
            variables: vec![
                XactVariable { name: "Distance".into(), accessibility: 0x6, initial: 0.0, min: 0.0, max: 9.0 },
                XactVariable { name: "Volume".into(), accessibility: 0x5, initial: 0.0, min: 0.0, max: 1.0 },
            ],
            volume_variable: 1,
            base_centibels: 0.0,
            curve: Some(RpcCurve {
                points: vec![
                    RpcPoint { x: 0.0, y: -2000.0, kind: RpcPointType::Linear },
                    RpcPoint { x: 1.0, y: 0.0, kind: RpcPointType::Linear },
                ],
            }),
        }));
        let c = b.get_cue("Music_2").unwrap();
        let id = b.id(c).unwrap();
        // A new cue starts at the gain of Volume's initial value (0 -> -20 dB), not at 1.0.
        assert!((b.streams().volume(id).unwrap() - 0.1).abs() < 1e-6);
        b.set_variable(c, "Volume", 1.0).unwrap();
        assert!((b.streams().volume(id).unwrap() - 1.0).abs() < 1e-6);
        // Linear in dB: halfway is -10 dB.
        b.set_variable(c, "Volume", 0.5).unwrap();
        assert!((b.streams().volume(id).unwrap() - 10f32.powf(-0.5)).abs() < 1e-5);
        // Clamped to the variable's range.
        b.set_variable(c, "Volume", 4.0).unwrap();
        assert!((b.streams().volume(id).unwrap() - 1.0).abs() < 1e-6);
        // A read-only variable is ignored (FNA ignores FACT's error code); an unknown one throws.
        b.set_variable(c, "Distance", 5.0).unwrap();
        assert!((b.streams().volume(id).unwrap() - 1.0).abs() < 1e-6);
        let e = b.set_variable(c, "Pitch", 1.0).unwrap_err();
        assert!(e.0.contains("IndexOutOfRangeException"), "{e}");
    }

    #[test]
    fn audio_track_over_the_stream_backend() {
        use crate::music_cue::SharedMusicBackend;
        let shared: SharedMusicBackend = Arc::new(StdMutex::new(backend()));
        let mut t = CueAudioTrack::new(shared, "Music_4").unwrap();
        assert!(!t.is_playing() && !t.is_stopped());
        t.play().unwrap();
        t.pause().unwrap();
        assert!(t.is_playing() && t.is_paused());
        t.resume().unwrap();
        t.reuse().unwrap(); // stops the old cue, fetches a fresh one
        assert!(!t.is_playing() && !t.is_stopped());
        t.set_variable("Volume", 0.3).unwrap();
    }

    #[test]
    fn slots_run_out_and_stale_ids() {
        let m = MusicStreams::new(StreamConfig { max_tracks: 2, ..CFG });
        let a = m.load(Box::new(MemTrackSource::new(48_000, ramp(10), 0, 10))).unwrap();
        let _b = m.load(Box::new(MemTrackSource::new(48_000, ramp(10), 0, 10))).unwrap();
        assert!(m.load(Box::new(MemTrackSource::new(48_000, ramp(10), 0, 10))).is_none());
        m.unload(a);
        assert_eq!(m.state(a), None);
        let c = m.load(Box::new(MemTrackSource::new(48_000, ramp(10), 0, 10))).unwrap();
        assert_ne!(a, c);
        assert!(!m.play(a));
    }
}
