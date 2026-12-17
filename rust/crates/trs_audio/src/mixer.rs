//! The mixer core (plan 70, 8h2a): 64 voices, linear interpolation, pitch in octaves, pan, volume, loop,
//! quietest-voice stealing, `(sound, tick)` dedupe and a soft clip. It renders 512-frame blocks of 48 kHz interleaved
//! stereo `f32` into a caller buffer. It knows nothing of the sound decisions (`engine`) or the music decisions.
//!
//! **Real-time rule.** [`Mixer::render_block`] does no allocation, takes no lock and does no I/O. Sample data is an
//! [`Arc<[i16]>`] that the caller prepared before [`Mixer::start`]; the voice only clones the `Arc` (a counter bump).
//! When a voice ends, render only marks it finished: the `Arc` is released by the next `start` that reuses the slot or
//! by [`Mixer::reap`], both outside the render call, so the audio thread never frees a buffer.
//!
//! **Announced limits and stand-ins** (decision g2 pending, plan 70 8h scope):
//! - 64 voices ([`MAX_VOICES`]). A 65th start steals the quietest voice (see [`Mixer::start`]).
//! - The pan law is equal-power ([`pan_gains`]), the resampler is linear interpolation ([`lerp`]) and the pitch law is
//!   `2^octaves` ([`pitch_ratio`]). Vanilla's are FNA's and FAudio's own; they stay stand-ins until decision g2.
//!
//! A change of volume, pan or pitch ramps linearly over the next block (no zipper noise); a new voice starts at its
//! target gain.

use std::sync::Arc;

pub const MAX_VOICES: usize = 64;
pub const BLOCK_FRAMES: usize = 512;
pub const OUTPUT_RATE: u32 = 48_000;
/// Samples (not frames) in one output block: interleaved stereo.
pub const BLOCK_SAMPLES: usize = BLOCK_FRAMES * 2;
/// How many `(sound, tick)` pairs the dedupe remembers.
const DEDUPE_RING: usize = 64;
/// The soft clip is linear below this and approaches 1.0 above it.
pub const SOFT_CLIP_KNEE: f32 = 0.75;

/// Shared, immutable PCM16 sample data. Cloning only bumps the `Arc`.
#[derive(Clone, Debug)]
pub struct Sample {
    pub data: Arc<[i16]>,
    /// 1 or 2 (interleaved).
    pub channels: u8,
    pub sample_rate: u32,
    /// Loop region in frames (used when a voice is started looped). `loop_length == 0` means the whole sample.
    pub loop_start: u32,
    pub loop_length: u32,
}

impl Sample {
    pub fn frames(&self) -> usize {
        match self.channels {
            0 => 0,
            c => self.data.len() / c as usize,
        }
    }

    fn valid(&self) -> bool {
        (self.channels == 1 || self.channels == 2) && self.sample_rate > 0 && self.frames() > 0
    }

    /// The loop region as `(start, end)` in frames, clamped into the data; the whole sample when `loop_length` is 0.
    fn loop_region(&self) -> (usize, usize) {
        let frames = self.frames();
        let start = (self.loop_start as usize).min(frames.saturating_sub(1));
        let end = if self.loop_length == 0 { frames } else { (start + self.loop_length as usize).min(frames) };
        if end <= start {
            (0, frames)
        } else {
            (start, end)
        }
    }
}

/// What the caller sets on a voice. `pan` is -1 (left) to 1 (right); `pitch` is in octaves (-1 to 1, as XNA).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceParams {
    pub volume: f32,
    pub pan: f32,
    pub pitch: f32,
    pub looped: bool,
}

impl Default for VoiceParams {
    fn default() -> VoiceParams {
        VoiceParams { volume: 1.0, pan: 0.0, pitch: 0.0, looped: false }
    }
}

/// A handle to a started voice. It goes stale when the slot is reused (the generation differs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VoiceId {
    slot: u8,
    generation: u32,
}

/// The result of [`Mixer::start`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartOutcome {
    Started(VoiceId),
    /// All 64 voices were busy; `victim` (the quietest) was cut and its slot reused.
    Stolen { id: VoiceId, victim: VoiceId },
    /// The same sound was already started in the same tick.
    Deduped,
    /// Invalid sample, or all voices busy and every one is louder than the new sound.
    Rejected,
}

impl StartOutcome {
    pub fn id(&self) -> Option<VoiceId> {
        match *self {
            StartOutcome::Started(id) | StartOutcome::Stolen { id, .. } => Some(id),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VoiceState {
    Free,
    Playing,
    Paused,
    /// Ended or stopped; the sample `Arc` is still held until the slot is reused or [`Mixer::reap`].
    Finished,
}

struct Voice {
    state: VoiceState,
    generation: u32,
    /// Start order, for the stealing tie-break.
    seq: u64,
    sample: Option<Sample>,
    /// Read position in source frames.
    pos: f64,
    params: VoiceParams,
    /// The gains applied at the end of the previous block (the ramp's start).
    gain_l: f32,
    gain_r: f32,
    fresh: bool,
}

impl Voice {
    fn empty() -> Voice {
        Voice {
            state: VoiceState::Free,
            generation: 0,
            seq: 0,
            sample: None,
            pos: 0.0,
            params: VoiceParams::default(),
            gain_l: 0.0,
            gain_r: 0.0,
            fresh: true,
        }
    }

    fn channels(&self) -> u8 {
        self.sample.as_ref().map_or(1, |s| s.channels)
    }

    /// The gains the voice is heading to.
    fn target_gains(&self) -> (f32, f32) {
        let g = self.params.volume.max(0.0);
        let (pl, pr) = pan_gains(self.params.pan, self.channels());
        (g * pl, g * pr)
    }

    /// How loud the voice is, for stealing.
    fn loudness(&self) -> f32 {
        let (l, r) = self.target_gains();
        l.max(r)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The laws that wait on decision g2. Each is one small function with the plan's stand-in.
// ---------------------------------------------------------------------------------------------------------------

/// DECISION g2 pending: vanilla's pan law is FNA's (FAudio's output matrix); this is the plan's stand-in, equal-power.
///
/// Returns the gain for the left and for the right output channel. A mono source is split between the channels
/// (centre is -3 dB each, `cos` and `sin` of a quarter circle). A stereo source keeps its two channels, each scaled by
/// the equal-power gain times sqrt(2) and capped at 1, so the centre is unity and a hard pan silences the far side.
pub fn pan_gains(pan: f32, source_channels: u8) -> (f32, f32) {
    let pan = if pan.is_nan() { 0.0 } else { pan.clamp(-1.0, 1.0) };
    let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
    let (s, c) = angle.sin_cos();
    if source_channels >= 2 {
        ((c * std::f32::consts::SQRT_2).min(1.0), (s * std::f32::consts::SQRT_2).min(1.0))
    } else {
        (c, s)
    }
}

/// DECISION g2 pending: vanilla's pitch law is FNA's (a frequency ratio from `XNAToFrequencyRatio`); this is the
/// plan's stand-in, `2^octaves` with the XNA range of one octave each way.
pub fn pitch_ratio(pitch_octaves: f32) -> f64 {
    let p = if pitch_octaves.is_nan() { 0.0 } else { pitch_octaves.clamp(-1.0, 1.0) };
    (p as f64).exp2()
}

/// DECISION g2 pending: the resampler's interpolation (linear, the plan's stand-in).
#[inline]
pub fn lerp(a: f32, b: f32, frac: f32) -> f32 {
    a + (b - a) * frac
}

/// The soft clip: linear up to [`SOFT_CLIP_KNEE`], then `knee + (1-knee) * t/(1+t)`, which stays below 1.0 and has
/// the same slope at the knee (no kink).
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= SOFT_CLIP_KNEE {
        return x;
    }
    let room = 1.0 - SOFT_CLIP_KNEE;
    let t = (a - SOFT_CLIP_KNEE) / room;
    let y = SOFT_CLIP_KNEE + room * (t / (1.0 + t));
    if x < 0.0 {
        -y
    } else {
        y
    }
}

#[inline]
fn frame_at(data: &[i16], channels: u8, idx: usize) -> (f32, f32) {
    const K: f32 = 1.0 / 32768.0;
    if channels == 2 {
        (data[idx * 2] as f32 * K, data[idx * 2 + 1] as f32 * K)
    } else {
        let s = data[idx] as f32 * K;
        (s, s)
    }
}

/// The mixer. Single owner (the audio thread, or the caller that renders); the sound decisions talk to it through
/// whatever adaptor the live wiring (8h9) builds.
pub struct Mixer {
    voices: [Voice; MAX_VOICES],
    next_seq: u64,
    master: f32,
    recent: [(u32, u64); DEDUPE_RING],
    recent_len: usize,
    recent_next: usize,
}

impl Default for Mixer {
    fn default() -> Mixer {
        Mixer::new()
    }
}

impl Mixer {
    pub fn new() -> Mixer {
        Mixer {
            voices: std::array::from_fn(|_| Voice::empty()),
            next_seq: 0,
            master: 1.0,
            recent: [(0, 0); DEDUPE_RING],
            recent_len: 0,
            recent_next: 0,
        }
    }

    pub fn set_master_volume(&mut self, v: f32) {
        self.master = if v.is_nan() { 0.0 } else { v.max(0.0) };
    }

    /// Starts a voice. `sound` and `tick` form the dedupe key: a second start of the same `sound` in the same `tick`
    /// is [`StartOutcome::Deduped`] (it cannot be reused later, the key is remembered for the last 64 starts).
    ///
    /// Slot choice: a free slot, then a finished one (its `Arc` is dropped here). With none, the quietest voice
    /// (smallest `volume x pan gain`, oldest first on a tie) is cut, but only if the new voice is at least as loud;
    /// otherwise the new start is [`StartOutcome::Rejected`].
    pub fn start(&mut self, sound: u32, tick: u64, sample: &Sample, params: VoiceParams) -> StartOutcome {
        if !sample.valid() {
            return StartOutcome::Rejected;
        }
        let n = self.recent_len;
        if self.recent[..n].iter().any(|&(s, t)| s == sound && t == tick) {
            return StartOutcome::Deduped;
        }

        let mut victim: Option<VoiceId> = None;
        let slot = if let Some(i) = self.voices.iter().position(|v| v.state == VoiceState::Free) {
            i
        } else if let Some(i) = self.voices.iter().position(|v| v.state == VoiceState::Finished) {
            i
        } else {
            let mut best = 0usize;
            let mut best_key = (f32::INFINITY, u64::MAX);
            for (i, v) in self.voices.iter().enumerate() {
                let key = (v.loudness(), v.seq);
                if key.0 < best_key.0 || (key.0 == best_key.0 && key.1 < best_key.1) {
                    best = i;
                    best_key = key;
                }
            }
            let mut probe = Voice::empty();
            probe.params = params;
            probe.sample = Some(sample.clone());
            if probe.loudness() < best_key.0 {
                return StartOutcome::Rejected;
            }
            victim = Some(VoiceId { slot: best as u8, generation: self.voices[best].generation });
            best
        };

        // Remember the dedupe key only for starts that happen.
        self.recent[self.recent_next] = (sound, tick);
        self.recent_next = (self.recent_next + 1) % DEDUPE_RING;
        if self.recent_len < DEDUPE_RING {
            self.recent_len += 1;
        }

        let seq = self.next_seq;
        self.next_seq += 1;
        let v = &mut self.voices[slot];
        v.generation = v.generation.wrapping_add(1);
        v.seq = seq;
        v.state = VoiceState::Playing;
        v.sample = Some(sample.clone());
        v.pos = 0.0;
        v.params = params;
        v.fresh = true;
        let id = VoiceId { slot: slot as u8, generation: v.generation };
        match victim {
            Some(victim) => StartOutcome::Stolen { id, victim },
            None => StartOutcome::Started(id),
        }
    }

    fn voice_mut(&mut self, id: VoiceId) -> Option<&mut Voice> {
        let v = self.voices.get_mut(id.slot as usize)?;
        if v.generation == id.generation && v.state != VoiceState::Free {
            Some(v)
        } else {
            None
        }
    }

    fn voice_ref(&self, id: VoiceId) -> Option<&Voice> {
        let v = self.voices.get(id.slot as usize)?;
        if v.generation == id.generation && v.state != VoiceState::Free {
            Some(v)
        } else {
            None
        }
    }

    /// Replaces the voice's volume, pan and pitch (the loop flag is kept). False for a stale or finished voice.
    pub fn set_params(&mut self, id: VoiceId, volume: f32, pan: f32, pitch: f32) -> bool {
        match self.voice_mut(id) {
            Some(v) if v.state != VoiceState::Finished => {
                v.params.volume = volume;
                v.params.pan = pan;
                v.params.pitch = pitch;
                true
            }
            _ => false,
        }
    }

    pub fn set_looped(&mut self, id: VoiceId, looped: bool) -> bool {
        match self.voice_mut(id) {
            Some(v) if v.state != VoiceState::Finished => {
                v.params.looped = looped;
                true
            }
            _ => false,
        }
    }

    /// Stops a voice at once (the next block does not contain it).
    pub fn stop(&mut self, id: VoiceId) -> bool {
        match self.voice_mut(id) {
            Some(v) if v.state != VoiceState::Finished => {
                v.state = VoiceState::Finished;
                true
            }
            _ => false,
        }
    }

    pub fn pause(&mut self, id: VoiceId) -> bool {
        match self.voice_mut(id) {
            Some(v) if v.state == VoiceState::Playing => {
                v.state = VoiceState::Paused;
                true
            }
            _ => false,
        }
    }

    pub fn resume(&mut self, id: VoiceId) -> bool {
        match self.voice_mut(id) {
            Some(v) if v.state == VoiceState::Paused => {
                v.state = VoiceState::Playing;
                true
            }
            _ => false,
        }
    }

    /// True while the voice is started and not finished (a paused voice is not playing).
    pub fn is_playing(&self, id: VoiceId) -> bool {
        self.voice_ref(id).is_some_and(|v| v.state == VoiceState::Playing)
    }

    pub fn is_paused(&self, id: VoiceId) -> bool {
        self.voice_ref(id).is_some_and(|v| v.state == VoiceState::Paused)
    }

    /// The number of voices that are playing or paused.
    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| matches!(v.state, VoiceState::Playing | VoiceState::Paused)).count()
    }

    /// Releases the sample `Arc` of every finished voice. Call it outside the render path (the render only marks
    /// voices finished). Returns how many were released.
    pub fn reap(&mut self) -> usize {
        let mut n = 0;
        for v in self.voices.iter_mut() {
            if v.state == VoiceState::Finished {
                v.sample = None;
                v.state = VoiceState::Free;
                n += 1;
            }
        }
        n
    }

    /// Mixes one block into `out` (interleaved stereo, overwritten). No allocation, lock or I/O.
    pub fn render_block(&mut self, out: &mut [f32; BLOCK_SAMPLES]) {
        self.render_block_with(out, |_| {});
    }

    /// [`render_block`](Mixer::render_block) with one more source summed in before the master volume and the soft
    /// clip: `extra` gets the block with the voices already mixed and adds its own samples (the streamed music,
    /// `MusicStreams::mix_into`). Generic over the closure, so no allocation.
    pub fn render_block_with(&mut self, out: &mut [f32; BLOCK_SAMPLES], extra: impl FnOnce(&mut [f32; BLOCK_SAMPLES])) {
        out.fill(0.0);
        for v in self.voices.iter_mut() {
            if v.state == VoiceState::Playing {
                mix_voice(v, out);
            }
        }
        extra(out);
        let m = self.master;
        for x in out.iter_mut() {
            *x = soft_clip(*x * m);
        }
    }
}

fn mix_voice(v: &mut Voice, out: &mut [f32; BLOCK_SAMPLES]) {
    let Some(sample) = v.sample.as_ref() else {
        v.state = VoiceState::Finished;
        return;
    };
    let data: &[i16] = &sample.data;
    let channels = sample.channels;
    let frames = sample.frames();
    let (loop_start, loop_end) = sample.loop_region();
    let looped = v.params.looped;
    let step = pitch_ratio(v.params.pitch) * sample.sample_rate as f64 / OUTPUT_RATE as f64;

    let (tl, tr) = {
        let g = v.params.volume.max(0.0);
        let (pl, pr) = pan_gains(v.params.pan, channels);
        (g * pl, g * pr)
    };
    if v.fresh {
        v.gain_l = tl;
        v.gain_r = tr;
        v.fresh = false;
    }
    let dl = (tl - v.gain_l) / BLOCK_FRAMES as f32;
    let dr = (tr - v.gain_r) / BLOCK_FRAMES as f32;
    let mut gl = v.gain_l;
    let mut gr = v.gain_r;
    let mut pos = v.pos;
    let mut ended = false;

    for f in 0..BLOCK_FRAMES {
        if looped {
            if pos >= loop_end as f64 {
                let len = (loop_end - loop_start) as f64;
                pos = loop_start as f64 + (pos - loop_end as f64) % len;
            }
        } else if pos >= frames as f64 {
            ended = true;
            break;
        }
        let i = pos as usize;
        let frac = (pos - i as f64) as f32;
        let (a_l, a_r) = frame_at(data, channels, i);
        let next = i + 1;
        let (b_l, b_r) = if looped && next >= loop_end {
            frame_at(data, channels, loop_start)
        } else if next >= frames {
            (0.0, 0.0)
        } else {
            frame_at(data, channels, next)
        };
        let sl = lerp(a_l, b_l, frac);
        let sr = lerp(a_r, b_r, frac);
        gl += dl;
        gr += dr;
        // Mono sources are the same on both sides, so the pan gains split them.
        out[f * 2] += sl * gl;
        out[f * 2 + 1] += sr * gr;
        pos += step;
    }
    v.gain_l = tl;
    v.gain_r = tr;
    v.pos = pos;
    if !looped && !ended && pos >= frames as f64 {
        ended = true;
    }
    if ended {
        v.state = VoiceState::Finished;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    // A counting allocator: per thread, so parallel tests do not disturb each other. It counts allocations,
    // reallocations and frees made by the thread that reads the counter.
    thread_local! {
        static EVENTS: Cell<u64> = const { Cell::new(0) };
    }

    struct Counting;

    fn bump() {
        let _ = EVENTS.try_with(|c| c.set(c.get() + 1));
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            bump();
            System.alloc(l)
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            bump();
            System.dealloc(p, l)
        }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
            bump();
            System.realloc(p, l, n)
        }
        unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
            bump();
            System.alloc_zeroed(l)
        }
    }

    #[global_allocator]
    static A: Counting = Counting;

    pub(crate) fn events() -> u64 {
        EVENTS.with(|c| c.get())
    }

    fn mono(rate: u32, data: Vec<i16>) -> Sample {
        Sample { data: data.into(), channels: 1, sample_rate: rate, loop_start: 0, loop_length: 0 }
    }

    fn ramp_sample(frames: usize, channels: u8, rate: u32) -> Sample {
        let mut d = Vec::new();
        for f in 0..frames {
            for c in 0..channels as usize {
                d.push((((f * 37 + c * 1000) % 20000) as i32 - 10000) as i16);
            }
        }
        Sample { data: d.into(), channels, sample_rate: rate, loop_start: 0, loop_length: 0 }
    }

    fn render(m: &mut Mixer) -> Box<[f32; BLOCK_SAMPLES]> {
        let mut b = Box::new([0.0f32; BLOCK_SAMPLES]);
        m.render_block(&mut b);
        b
    }

    /// An independent reference: closed-form positions in f64, same laws through the public fns.
    fn reference(s: &Sample, p: VoiceParams, blocks: usize) -> Vec<f32> {
        let step = pitch_ratio(p.pitch) * s.sample_rate as f64 / OUTPUT_RATE as f64;
        let (pl, pr) = pan_gains(p.pan, s.channels);
        let frames = s.frames();
        let (ls, le) = s.loop_region();
        let get = |i: usize| -> (f64, f64) {
            let (a, b) = frame_at(&s.data, s.channels, i);
            (a as f64, b as f64)
        };
        let mut out = vec![0.0f32; blocks * BLOCK_SAMPLES];
        for f in 0..blocks * BLOCK_FRAMES {
            let mut pos = f as f64 * step;
            if p.looped {
                if pos >= le as f64 {
                    pos = ls as f64 + (pos - le as f64) % (le - ls) as f64;
                }
            } else if pos >= frames as f64 {
                break;
            }
            let i = pos as usize;
            let fr = pos - i as f64;
            let next = i + 1;
            let b = if p.looped && next >= le {
                get(ls)
            } else if next >= frames {
                (0.0, 0.0)
            } else {
                get(next)
            };
            let a = get(i);
            let l = a.0 + (b.0 - a.0) * fr;
            let r = a.1 + (b.1 - a.1) * fr;
            out[f * 2] = (l * (p.volume * pl) as f64) as f32;
            out[f * 2 + 1] = (r * (p.volume * pr) as f64) as f32;
        }
        out
    }

    fn assert_close(a: &[f32], b: &[f32], tol: f32) {
        assert_eq!(a.len(), b.len());
        for (i, (x, y)) in a.iter().zip(b).enumerate() {
            assert!((x - y).abs() <= tol, "sample {i}: {x} vs {y}");
        }
    }

    #[test]
    fn silent_block() {
        let mut m = Mixer::new();
        let b = render(&mut m);
        assert!(b.iter().all(|&x| x == 0.0));
        assert_eq!(m.active_voices(), 0);
    }

    #[test]
    fn matches_reference_mono_pitch_pan() {
        let s = ramp_sample(5000, 1, 44_100);
        let p = VoiceParams { volume: 0.4, pan: -0.3, pitch: 0.37, looped: false };
        let mut m = Mixer::new();
        let id = m.start(1, 0, &s, p).id().unwrap();
        let mut got = Vec::new();
        for _ in 0..3 {
            got.extend_from_slice(&*render(&mut m));
        }
        assert!(!m.is_playing(id) || got.len() == 3 * BLOCK_SAMPLES);
        assert_close(&got, &reference(&s, p, 3), 1e-4);
    }

    #[test]
    fn matches_reference_stereo_looped_with_region() {
        let mut s = ramp_sample(3000, 2, 48_000);
        s.loop_start = 500;
        s.loop_length = 1200;
        let p = VoiceParams { volume: 0.3, pan: 0.5, pitch: -0.2, looped: true };
        let mut m = Mixer::new();
        m.start(2, 0, &s, p);
        let mut got = Vec::new();
        for _ in 0..6 {
            got.extend_from_slice(&*render(&mut m));
        }
        assert_close(&got, &reference(&s, p, 6), 1e-4);
    }

    #[test]
    fn one_shot_ends_and_arc_released_outside_render() {
        let s = ramp_sample(300, 1, 48_000);
        let mut m = Mixer::new();
        let id = m.start(1, 0, &s, VoiceParams::default()).id().unwrap();
        assert_eq!(Arc::strong_count(&s.data), 2);
        render(&mut m);
        assert!(!m.is_playing(id));
        assert_eq!(Arc::strong_count(&s.data), 2, "render must not release the buffer");
        assert_eq!(m.reap(), 1);
        assert_eq!(Arc::strong_count(&s.data), 1);
        assert!(!m.set_params(id, 1.0, 0.0, 0.0));
    }

    #[test]
    fn stale_id_after_slot_reuse() {
        let s = ramp_sample(100, 1, 48_000);
        let mut m = Mixer::new();
        let a = m.start(1, 0, &s, VoiceParams::default()).id().unwrap();
        assert!(m.stop(a));
        let b = m.start(2, 1, &s, VoiceParams::default()).id().unwrap();
        assert_ne!(a, b);
        assert!(!m.is_playing(a));
        assert!(m.is_playing(b));
    }

    #[test]
    fn dedupe_same_sound_same_tick() {
        let s = ramp_sample(1000, 1, 48_000);
        let mut m = Mixer::new();
        assert!(m.start(7, 10, &s, VoiceParams::default()).id().is_some());
        assert_eq!(m.start(7, 10, &s, VoiceParams::default()), StartOutcome::Deduped);
        assert!(m.start(7, 11, &s, VoiceParams::default()).id().is_some());
        assert!(m.start(8, 10, &s, VoiceParams::default()).id().is_some());
        assert_eq!(m.active_voices(), 3);
    }

    #[test]
    fn stealing_takes_the_quietest_oldest_and_rejects_quieter() {
        let s = mono(48_000, vec![1000; 48_000]);
        let mut m = Mixer::new();
        let mut ids = Vec::new();
        for i in 0..MAX_VOICES {
            // volumes 0.5 .. 0.99, voice 10 and voice 20 tie as the quietest (0.2).
            let vol = if i == 10 || i == 20 { 0.2 } else { 0.5 + i as f32 * 0.005 };
            let p = VoiceParams { volume: vol, pan: 0.0, pitch: 0.0, looped: true };
            ids.push(m.start(i as u32, 0, &s, p).id().unwrap());
        }
        assert_eq!(m.active_voices(), 64);
        let loud = VoiceParams { volume: 0.9, ..VoiceParams::default() };
        match m.start(100, 1, &s, loud) {
            StartOutcome::Stolen { id, victim } => {
                assert_eq!(victim, ids[10], "tie goes to the older voice");
                assert!(m.is_playing(id));
                assert!(!m.is_playing(ids[10]));
            }
            o => panic!("{o:?}"),
        }
        // Now the quietest is voice 20 (0.2); a 0.1 voice is quieter than every voice and is rejected.
        let quiet = VoiceParams { volume: 0.1, ..VoiceParams::default() };
        assert_eq!(m.start(101, 2, &s, quiet), StartOutcome::Rejected);
        match m.start(102, 3, &s, VoiceParams { volume: 0.2, ..VoiceParams::default() }) {
            StartOutcome::Stolen { victim, .. } => assert_eq!(victim, ids[20]),
            o => panic!("{o:?}"),
        }
        assert_eq!(m.active_voices(), 64);
    }

    #[test]
    fn soft_clip_shape() {
        assert_eq!(soft_clip(0.5), 0.5);
        assert_eq!(soft_clip(-0.7), -0.7);
        assert!((soft_clip(SOFT_CLIP_KNEE) - SOFT_CLIP_KNEE).abs() < 1e-7);
        let mut prev = soft_clip(SOFT_CLIP_KNEE);
        for i in 1..200 {
            let x = SOFT_CLIP_KNEE + i as f32 * 0.1;
            let y = soft_clip(x);
            assert!(y > prev && y < 1.0, "x={x} y={y}");
            assert_eq!(soft_clip(-x), -y);
            prev = y;
        }
    }

    #[test]
    fn many_loud_voices_stay_below_one() {
        let s = mono(48_000, vec![32000; 48_000]);
        let mut m = Mixer::new();
        for i in 0..MAX_VOICES {
            m.start(i as u32, 0, &s, VoiceParams { looped: true, ..VoiceParams::default() });
        }
        let b = render(&mut m);
        assert!(b.iter().all(|x| x.abs() < 1.0));
        assert!(b.iter().all(|x| *x > 0.9));
    }

    #[test]
    fn pan_law_is_equal_power() {
        let (l, r) = pan_gains(0.0, 1);
        assert!((l - r).abs() < 1e-6);
        assert!((l * l + r * r - 1.0).abs() < 1e-6);
        for i in -10..=10 {
            let (l, r) = pan_gains(i as f32 / 10.0, 1);
            assert!((l * l + r * r - 1.0).abs() < 1e-5);
        }
        assert_eq!(pan_gains(-1.0, 1).1, 0.0f32.max(pan_gains(-1.0, 1).1));
        assert!(pan_gains(-1.0, 1).1.abs() < 1e-6);
        assert!(pan_gains(2.0, 1).0.abs() < 1e-6, "pan clamps");
        let (l, r) = pan_gains(0.0, 2);
        assert!((l - 1.0).abs() < 1e-6 && (r - 1.0).abs() < 1e-6, "stereo centre is unity");
        assert!(pan_gains(1.0, 2).0.abs() < 1e-6);
    }

    #[test]
    fn pitch_law_octaves() {
        assert_eq!(pitch_ratio(0.0), 1.0);
        assert!((pitch_ratio(1.0) - 2.0).abs() < 1e-12);
        assert!((pitch_ratio(-1.0) - 0.5).abs() < 1e-12);
        assert!((pitch_ratio(5.0) - 2.0).abs() < 1e-12, "clamped to one octave");
    }

    #[test]
    fn param_changes_ramp_without_a_jump() {
        let s = mono(48_000, vec![16000; 48_000]);
        let mut m = Mixer::new();
        let id = m.start(1, 0, &s, VoiceParams { volume: 1.0, pan: -1.0, pitch: 0.0, looped: true }).id().unwrap();
        let b1 = render(&mut m);
        let end1 = b1[BLOCK_SAMPLES - 2];
        m.set_params(id, 0.0, -1.0, 0.0);
        let b2 = render(&mut m);
        assert!(b2[0] < end1 && b2[0] > end1 - 0.01, "first frame close to the old gain: {} {}", b2[0], end1);
        assert!(b2[BLOCK_SAMPLES - 2].abs() < 1e-3);
    }

    #[test]
    fn pause_resume_stop() {
        let s = mono(48_000, vec![8000; 48_000]);
        let mut m = Mixer::new();
        let id = m.start(1, 0, &s, VoiceParams { looped: true, ..VoiceParams::default() }).id().unwrap();
        assert!(m.pause(id));
        assert!(!m.is_playing(id) && m.is_paused(id));
        assert!(render(&mut m).iter().all(|&x| x == 0.0));
        assert!(m.resume(id));
        assert!(render(&mut m).iter().any(|&x| x != 0.0));
        assert!(m.stop(id));
        assert!(render(&mut m).iter().all(|&x| x == 0.0));
    }

    #[test]
    fn render_does_no_allocation_or_free() {
        let loop_s = ramp_sample(4000, 2, 44_100);
        let short = ramp_sample(900, 1, 22_050);
        let mut m = Mixer::new();
        for i in 0..MAX_VOICES {
            let looped = i % 2 == 0;
            let s = if looped { &loop_s } else { &short };
            let p = VoiceParams { volume: 0.3, pan: (i as f32 - 32.0) / 32.0, pitch: (i as f32 % 7.0) / 7.0, looped };
            assert!(m.start(i as u32, 0, s, p).id().is_some());
        }
        let mut buf = Box::new([0.0f32; BLOCK_SAMPLES]);
        let before = events();
        for _ in 0..200 {
            m.render_block(&mut buf);
        }
        let after = events();
        assert_eq!(after - before, 0, "render touched the allocator");
        // The short voices ended during those blocks without releasing their buffers.
        assert_eq!(m.active_voices(), 32);
        assert_eq!(m.reap(), 32);
    }
}
