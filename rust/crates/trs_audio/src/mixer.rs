//! The mixer core (plan 70, 8h2a): 64 voices, linear interpolation, pitch in octaves, pan, volume, loop,
//! quietest-voice stealing, `(sound, tick)` dedupe and a soft clip. It renders 512-frame blocks of 48 kHz interleaved
//! stereo `f32` into a caller buffer. It knows nothing of the sound decisions (`engine`) or the music decisions.
//!
//! **Real-time rule.** [`Mixer::render_block`] does no allocation, takes no lock and does no I/O. Sample data is an
//! [`Arc<[i16]>`] that the caller prepared before [`Mixer::start`]; the voice only clones the `Arc` (a counter bump).
//! When a voice ends, render only marks it finished: the `Arc` is released by the next `start` that reuses the slot or
//! by [`Mixer::reap`], both outside the render call, so the audio thread never frees a buffer.
//!
//! **Laws** (decision g2, read from FNA `SoundEffectInstance.cs` and FAudio `FAudio_internal.c`,
//! `FAudio_internal_simd.c`, `FAudio.c`; see the plan 70 section `8h1b-g2 status`):
//! - 64 voices ([`MAX_VOICES`], ours). A 65th start steals the quietest voice (see [`Mixer::start`]).
//! - Pan is FNA's output matrix ([`pan_matrix`]: a 2x2 blend for a stereo source, per-channel gains for a mono one),
//!   pitch is `2^octaves` as a frequency ratio clamped like FAudio ([`freq_ratio`]), and the resampler is FAudio's
//!   linear one over a 32.32 fixed-point position with a leading silent frame ([`resample_step`], [`start_offset`],
//!   [`lerp`], [`fixed_frac`]).
//!
//! A change of volume, pan or pitch ramps linearly over the next block (no zipper noise); a new voice starts at its
//! target gain. FAudio has no ramp (it applies the new matrix at the next 10 ms update): this is our one deliberate
//! difference in the voice path.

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
    /// Read position in source frames, 32.32 fixed point (FAudio's `resampleOffset`). `-1.0` at the start of a
    /// resampled voice: the leading silent frame.
    off: i64,
    params: VoiceParams,
    /// The matrix gains applied at the end of the previous block (the ramp's start).
    gain: [f32; 4],
    fresh: bool,
    /// The default voice filter's state per source channel (FAudio's low-pass and band-pass state variables).
    filt: [VoiceFilterState; 2],
}

impl Voice {
    fn empty() -> Voice {
        Voice {
            state: VoiceState::Free,
            generation: 0,
            seq: 0,
            sample: None,
            off: 0,
            params: VoiceParams::default(),
            gain: [0.0; 4],
            fresh: true,
            filt: [VoiceFilterState::default(); 2],
        }
    }

    fn channels(&self) -> u8 {
        self.sample.as_ref().map_or(1, |s| s.channels)
    }

    /// The matrix gains the voice is heading to: volume times the pan matrix (FAudio's `FAudio_RecalcMixMatrix`).
    fn target_gains(&self) -> [f32; 4] {
        let g = clamp_volume(self.params.volume);
        let m = pan_matrix(self.params.pan, self.channels());
        [g * m[0], g * m[1], g * m[2], g * m[3]]
    }

    /// How loud the voice is, for stealing: the largest absolute matrix gain.
    fn loudness(&self) -> f32 {
        self.target_gains().iter().fold(0.0f32, |a, g| a.max(g.abs()))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The laws (decision g2): FNA's `SoundEffectInstance` and FAudio's voice mixing.
// ---------------------------------------------------------------------------------------------------------------

/// FAudio's `FAUDIO_MAX_VOLUME_LEVEL`: `FAudioVoice_SetVolume` clamps to plus or minus this (FNA's `Volume` setter
/// accepts the same range, where XNA allowed 0 to 1). A negative volume inverts the phase.
pub const MAX_VOLUME_LEVEL: f32 = 16_777_216.0;

/// FAudio's `FAUDIO_MIN_FREQ_RATIO` (1/1024).
pub const MIN_FREQ_RATIO: f32 = 1.0 / 1024.0;

/// The frequency ratio ceiling of an FNA `SoundEffectInstance` voice: FNA creates its voices with
/// `FAUDIO_DEFAULT_FREQ_RATIO` (2.0) as the maximum unless `FNA_SOUNDEFFECT_UNCAPPED_PITCH=1` (1024). Vanilla Terraria
/// runs without that variable, and pitch is within one octave (ratio 2.0), so the cap never bites.
pub const MAX_FREQ_RATIO: f32 = 2.0;

/// FAudio's fixed point: 32 fractional bits (`FIXED_PRECISION`).
pub const FIXED_PRECISION: u32 = 32;
/// `FIXED_ONE`: 1.0 in the 32.32 position.
pub const FIXED_ONE: i64 = 1 << FIXED_PRECISION;
const FIXED_FRACTION_MASK: i64 = FIXED_ONE - 1;

/// `FAudioVoice_SetVolume` (`FAudio.c`): clamp to plus or minus [`MAX_VOLUME_LEVEL`]. NaN counts as silence.
pub fn clamp_volume(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-MAX_VOLUME_LEVEL, MAX_VOLUME_LEVEL)
    }
}

/// FNA's output matrix for `SoundEffectInstance.Pan` (`SoundEffectInstance.SetPanMatrixCoefficients`), 2 output
/// channels. Returns `[LL, LR, RL, RR]`: the left output is `src_left * LL + src_right * LR` and the right output is
/// `src_left * RL + src_right * RR` (FAudio's `Mix_2in_2out` reads the matrix row by row, destination first).
///
/// - Stereo source: `pan <= 0`: `[1 + 0.5 pan, -0.5 pan, 0, 1 + pan]`; `pan > 0`: `[1 - pan, 0, 0.5 pan, 1 - 0.5 pan]`.
///   A hard pan does not silence a side: the far channel is blended into the near one. Centre is the identity (the
///   FAudio default for 2 to 2).
/// - Mono source: the left gain is `1 - pan` for `pan > 0` and 1 otherwise, the right gain is `1 + pan` for `pan < 0`
///   and 1 otherwise (so centre is unity on both sides, as the FAudio default for 1 to 2 is `{1, 1}`). The mono
///   source is returned as `[L, 0, R, 0]`, to be applied to a frame whose two channels are the same.
///
/// `pan` outside -1..1 is an `ArgumentOutOfRangeException` in FNA; here it is clamped (NaN is centre).
pub fn pan_matrix(pan: f32, source_channels: u8) -> [f32; 4] {
    let pan = if pan.is_nan() { 0.0 } else { pan.clamp(-1.0, 1.0) };
    if source_channels >= 2 {
        if pan <= 0.0 {
            [0.5 * pan + 1.0, 0.5 * -pan, 0.0, pan + 1.0]
        } else {
            [-pan + 1.0, 0.0, 0.5 * pan, 0.5 * -pan + 1.0]
        }
    } else {
        let l = if pan > 0.0 { 1.0 - pan } else { 1.0 };
        let r = if pan < 0.0 { 1.0 + pan } else { 1.0 };
        [l, 0.0, r, 0.0]
    }
}

/// FNA's `SoundEffectInstance.UpdatePitch` and FAudio's `FAudioSourceVoice_SetFrequencyRatio`: the ratio is
/// `(float) Math.Pow(2.0, Pitch)` (no Doppler here), clamped to [`MIN_FREQ_RATIO`], [`MAX_FREQ_RATIO`]. `Pitch` is in
/// octaves; FNA throws outside -1..1, here it is clamped to that range first (NaN is 0).
pub fn freq_ratio(pitch_octaves: f32) -> f32 {
    let p = if pitch_octaves.is_nan() { 0.0 } else { pitch_octaves.clamp(-1.0, 1.0) };
    let r = 2.0f64.powf(p as f64) as f32;
    r.clamp(MIN_FREQ_RATIO, MAX_FREQ_RATIO)
}

/// FAudio's resample step (`FAudio_INTERNAL_MixSource`): `freqRatio * sourceRate / outputRate` in double precision,
/// then `double_to_fixed` (`x * 2^32 + 0.5`, truncated). A step of exactly [`FIXED_ONE`] means no resampling.
pub fn resample_step(freq_ratio: f32, source_rate: u32, output_rate: u32) -> u64 {
    let stepd = freq_ratio as f64 * source_rate as f64 / output_rate as f64;
    (stepd * FIXED_ONE as f64 + 0.5) as u64
}

/// The position a new stream starts at. FAudio puts one silent frame in front of a resampled stream (its comment: the
/// native engine does), so the offset starts at -1.0; with step 1.0 there is no resampling and no delay.
pub fn start_offset(step: u64) -> i64 {
    if step == FIXED_ONE as u64 {
        0
    } else {
        -FIXED_ONE
    }
}

/// FAudio's `fixed_to_float` for the fraction of a position (the integer part is dropped by the caller).
#[inline]
pub fn fixed_frac(off: i64) -> f32 {
    ((off & FIXED_FRACTION_MASK) as u64) as f32 * (1.0 / FIXED_ONE as f32)
}

/// FAudio's `lerp` (`FAudio_internal.h`): `first + (second - first) * coef`, evaluated in `f32`.
#[inline]
pub fn lerp(a: f32, b: f32, frac: f32) -> f32 {
    a + (b - a) * frac
}

/// FAudio's default voice filter (`FAUDIO_DEFAULT_FILTER_*`): low-pass, `Frequency` 1.0, `OneOverQ` 1.0, wet mix 1.0.
/// FNA creates every `SoundEffectInstance` voice with `FAUDIO_VOICE_USEFILTER` and never sets the parameters, so the
/// filter runs on every sample of every sound effect voice (`FAudio_INTERNAL_MixSource`: after the resampler, on the
/// source channels, before the matrix and the volume). With these values the filter is exactly a one-sample delay
/// (see [`voice_filter_lowpass`]): unity gain at every frequency. The 8h1b-g2 status guessed a roll-off (0.866 at
/// 8 kHz); the algebra and the test `voice_filter_is_a_one_sample_delay` show there is none.
pub const VOICE_FILTER_FREQUENCY: f32 = 1.0;
pub const VOICE_FILTER_ONE_OVER_Q: f32 = 1.0;

/// The state of one channel of the voice filter (a state-variable filter; `FAudio_INTERNAL_FilterVoice`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VoiceFilterState {
    pub low: f32,
    pub band: f32,
}

/// One sample through the voice filter, low-pass output (wet mix 1.0, so only the filtered signal): the low-pass
/// state moves by `frequency * band`, the high-pass is the input minus the new low-pass minus `one_over_q * band`,
/// and the band-pass moves by `frequency * high`. Pure, no allocation. At `frequency` 1 and `one_over_q` 1 the new band
/// state is `x - low`, so the next low state is the input: the output is the input delayed by one sample.
#[inline]
pub fn voice_filter_lowpass(st: &mut VoiceFilterState, x: f32, frequency: f32, one_over_q: f32) -> f32 {
    st.low += frequency * st.band;
    let high = x - st.low - one_over_q * st.band;
    st.band += frequency * high;
    st.low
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
    /// FAudio's default voice filter on the sound effect voices (on by default; tests of the other laws switch it off).
    voice_filter: bool,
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
            voice_filter: true,
            recent: [(0, 0); DEDUPE_RING],
            recent_len: 0,
            recent_next: 0,
        }
    }

    /// Switches the default voice filter ([`voice_filter_lowpass`]) for every voice. On by default (vanilla's state).
    pub fn set_voice_filter(&mut self, on: bool) {
        self.voice_filter = on;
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
        v.off = 0;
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
        let filter = self.voice_filter;
        for v in self.voices.iter_mut() {
            if v.state == VoiceState::Playing {
                mix_voice(v, out, filter);
            }
        }
        extra(out);
        let m = self.master;
        for x in out.iter_mut() {
            *x = soft_clip(*x * m);
        }
    }
}

fn mix_voice(v: &mut Voice, out: &mut [f32; BLOCK_SAMPLES], filter: bool) {
    let Some(sample) = v.sample.as_ref() else {
        v.state = VoiceState::Finished;
        return;
    };
    let data: &[i16] = &sample.data;
    let channels = sample.channels;
    let frames = sample.frames() as i64;
    let (loop_start, loop_end) = sample.loop_region();
    let (loop_start, loop_end) = (loop_start as i64, loop_end as i64);
    let looped = v.params.looped;
    let step = resample_step(freq_ratio(v.params.pitch), sample.sample_rate, OUTPUT_RATE) as i64;

    let target = v.target_gains();
    if v.fresh {
        v.filt = [VoiceFilterState::default(); 2];
        v.gain = target;
        v.off = start_offset(step as u64);
        v.fresh = false;
    }
    let mut d = [0.0f32; 4];
    let mut g = v.gain;
    for k in 0..4 {
        d[k] = (target[k] - v.gain[k]) / BLOCK_FRAMES as f32;
    }
    let mut off = v.off;
    let mut ended = false;

    for f in 0..BLOCK_FRAMES {
        let mut i = off >> FIXED_PRECISION;
        if looped {
            // FAudio decodes across the loop end into the loop start, so the stream is continuous: the frame after
            // the last loop frame is the first one, and the position keeps its fraction.
            if i >= loop_end {
                let len = loop_end - loop_start;
                let k = (i - loop_start) / len;
                off -= (k * len) << FIXED_PRECISION;
                i -= k * len;
            }
        } else if i >= frames {
            ended = true;
            break;
        }
        // Frame -1 is the silent lead-in of a resampled stream.
        let (a_l, a_r) = if i < 0 { (0.0, 0.0) } else { frame_at(data, channels, i as usize) };
        let next = i + 1;
        let (b_l, b_r) = if looped && next >= loop_end {
            frame_at(data, channels, loop_start as usize)
        } else if next >= frames {
            (0.0, 0.0)
        } else {
            frame_at(data, channels, next as usize)
        };
        let frac = fixed_frac(off);
        let mut sl = lerp(a_l, b_l, frac);
        let mut sr = lerp(a_r, b_r, frac);
        if filter {
            // The default voice filter, per source channel (a mono source is filtered once).
            sl = voice_filter_lowpass(&mut v.filt[0], sl, VOICE_FILTER_FREQUENCY, VOICE_FILTER_ONE_OVER_Q);
            sr = if channels == 2 {
                voice_filter_lowpass(&mut v.filt[1], sr, VOICE_FILTER_FREQUENCY, VOICE_FILTER_ONE_OVER_Q)
            } else {
                sl
            };
        }
        for k in 0..4 {
            g[k] += d[k];
        }
        // `Mix_2in_2out`: destination row by row. A mono source is the same on both sides ([L, 0, R, 0]).
        out[f * 2] += sl * g[0] + sr * g[1];
        out[f * 2 + 1] += sl * g[2] + sr * g[3];
        off += step;
    }
    v.gain = target;
    v.off = off;
    if !looped && !ended && (off >> FIXED_PRECISION) >= frames {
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

    /// An independent reference: closed-form fixed-point positions (i128, no accumulation, loop wrap by modulo),
    /// the same laws through the public fns, the matrix applied by hand.
    fn reference(s: &Sample, p: VoiceParams, blocks: usize) -> Vec<f32> {
        let step = resample_step(freq_ratio(p.pitch), s.sample_rate, OUTPUT_RATE) as i128;
        let m = pan_matrix(p.pan, s.channels);
        let frames = s.frames() as i128;
        let (ls, le) = s.loop_region();
        let (ls, le) = (ls as i128, le as i128);
        let start: i128 = if step == FIXED_ONE as i128 { 0 } else { -(FIXED_ONE as i128) };
        let get = |i: i128| -> (f32, f32) {
            if i < 0 {
                (0.0, 0.0)
            } else {
                frame_at(&s.data, s.channels, i as usize)
            }
        };
        let mut out = vec![0.0f32; blocks * BLOCK_SAMPLES];
        let mut fs = [VoiceFilterState::default(); 2];
        for f in 0..(blocks * BLOCK_FRAMES) as i128 {
            let mut off = start + f * step;
            let mut i = off >> 32;
            if p.looped {
                if i >= le {
                    let k = (i - ls) / (le - ls);
                    off -= (k * (le - ls)) << 32;
                    i -= k * (le - ls);
                }
            } else if i >= frames {
                break;
            }
            let frac = ((off & (FIXED_ONE as i128 - 1)) as f64 / FIXED_ONE as f64) as f32;
            let next = i + 1;
            let b = if p.looped && next >= le {
                get(ls)
            } else if next >= frames {
                (0.0, 0.0)
            } else {
                get(next)
            };
            let a = get(i);
            let l = voice_filter_lowpass(&mut fs[0], lerp(a.0, b.0, frac), 1.0, 1.0);
            let r = voice_filter_lowpass(&mut fs[1], lerp(a.1, b.1, frac), 1.0, 1.0);
            let v = p.volume;
            out[f as usize * 2] = l * (v * m[0]) + r * (v * m[1]);
            out[f as usize * 2 + 1] = l * (v * m[2]) + r * (v * m[3]);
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
    fn voice_filter_is_a_one_sample_delay() {
        // Any input, default parameters: y[n] = x[n-1] (so gain 1 at every frequency).
        let mut st = VoiceFilterState::default();
        let xs: Vec<f32> = (0..500).map(|i| ((i * 7919) % 2000) as f32 / 1000.0 - 1.0).collect();
        let mut prev = 0.0f32;
        for &x in &xs {
            let y = voice_filter_lowpass(&mut st, x, VOICE_FILTER_FREQUENCY, VOICE_FILTER_ONE_OVER_Q);
            assert!((y - prev).abs() < 1e-5, "{y} vs {prev}");
            prev = x;
        }
        // Other parameters do filter (F 0.5 attenuates a Nyquist-rate signal).
        let mut st = VoiceFilterState::default();
        let mut peak = 0.0f32;
        for i in 0..400 {
            let x = if i % 2 == 0 { 1.0 } else { -1.0 };
            let y = voice_filter_lowpass(&mut st, x, 0.5, 1.0);
            if i > 200 {
                peak = peak.max(y.abs());
            }
        }
        assert!(peak < 0.5, "{peak}");
    }

    #[test]
    fn filtered_voice_is_the_unfiltered_one_delayed_a_frame() {
        let s = ramp_sample(3000, 2, 44_100);
        let p = VoiceParams { volume: 0.5, pan: 0.3, pitch: 0.1, looped: true };
        let mut f = Mixer::new();
        let mut r = Mixer::new();
        r.set_voice_filter(false);
        f.start(1, 0, &s, p);
        r.start(1, 0, &s, p);
        let (mut fo, mut ro) = (Vec::new(), Vec::new());
        for _ in 0..3 {
            fo.extend_from_slice(&*render(&mut f));
            ro.extend_from_slice(&*render(&mut r));
        }
        assert_eq!(&fo[..2], &[0.0, 0.0]);
        // The soft clip is memoryless and the master is 1, so compare through the same clip: the filtered output
        // equals the raw output shifted by one frame (gain ramps differ only in the first block's gain: new voice, none).
        assert_close(&fo[2..], &ro[..ro.len() - 2], 2e-5);
    }

    #[test]
    fn voice_filter_first_samples_by_hand() {
        // x = 1,0,0: low += 1*band; high = x - low - band; band += high.
        let mut st = VoiceFilterState::default();
        assert_eq!(voice_filter_lowpass(&mut st, 1.0, 1.0, 1.0), 0.0); // high 1, band 1
        assert_eq!(voice_filter_lowpass(&mut st, 0.0, 1.0, 1.0), 1.0); // low 1, high -2, band -1
        assert_eq!(voice_filter_lowpass(&mut st, 0.0, 1.0, 1.0), 0.0); // low 0, high 0+1=1, band 0
        assert_eq!(st, VoiceFilterState { low: 0.0, band: 0.0 });
    }

    #[test]
    fn voice_filter_state_resets_for_a_new_voice() {
        let s = ramp_sample(2000, 2, 48_000);
        let p = VoiceParams::default();
        let mut m = Mixer::new();
        let a = m.start(1, 0, &s, p).id().unwrap();
        let first = render(&mut m).to_vec();
        m.stop(a);
        m.reap();
        m.start(2, 1, &s, p);
        assert_eq!(first, render(&mut m).to_vec());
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
        m.set_voice_filter(false);
        for i in 0..MAX_VOICES {
            m.start(i as u32, 0, &s, VoiceParams { looped: true, ..VoiceParams::default() });
        }
        let b = render(&mut m);
        assert!(b.iter().all(|x| x.abs() < 1.0));
        assert!(b.iter().all(|x| *x > 0.9));
    }

    #[test]
    fn pan_matrix_is_fnas() {
        // Centre: identity for stereo, unity on both sides for mono (the FAudio defaults).
        assert_eq!(pan_matrix(0.0, 2), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(pan_matrix(0.0, 1), [1.0, 0.0, 1.0, 0.0]);
        // Hard left: the left output takes half of the right channel; the right output keeps only its own side at 0.
        assert_eq!(pan_matrix(-1.0, 2), [0.5, 0.5, 0.0, 0.0]);
        // Hard right: the right output takes half of the left channel on top of half of its own.
        assert_eq!(pan_matrix(1.0, 2), [0.0, 0.0, 0.5, 0.5]);
        assert_eq!(pan_matrix(-0.5, 2), [0.75, 0.25, 0.0, 0.5]);
        assert_eq!(pan_matrix(0.5, 2), [0.5, 0.0, 0.25, 0.75]);
        // Mono is per-channel gains, linear: only the far side falls.
        assert_eq!(pan_matrix(-1.0, 1), [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(pan_matrix(0.25, 1), [0.75, 0.0, 1.0, 0.0]);
        assert_eq!(pan_matrix(-0.25, 1), [1.0, 0.0, 0.75, 0.0]);
        // Out of range clamps (FNA throws), NaN is centre.
        assert_eq!(pan_matrix(2.0, 1), pan_matrix(1.0, 1));
        assert_eq!(pan_matrix(f32::NAN, 2), pan_matrix(0.0, 2));
    }

    #[test]
    fn volume_clamp_is_faudios() {
        assert_eq!(clamp_volume(0.3), 0.3);
        assert_eq!(clamp_volume(-2.0), -2.0, "negative volume is allowed");
        assert_eq!(clamp_volume(1e12), MAX_VOLUME_LEVEL);
        assert_eq!(clamp_volume(-1e12), -MAX_VOLUME_LEVEL);
        assert_eq!(clamp_volume(f32::NAN), 0.0);
    }

    #[test]
    fn freq_ratio_and_step() {
        assert_eq!(freq_ratio(0.0), 1.0);
        assert_eq!(freq_ratio(1.0), 2.0);
        assert_eq!(freq_ratio(-1.0), 0.5);
        assert_eq!(freq_ratio(5.0), 2.0, "pitch clamps to one octave (FNA throws)");
        assert_eq!(freq_ratio(f32::NAN), 1.0);
        // Same rate and ratio 1: exactly FIXED_ONE, so no resampling and no lead-in.
        assert_eq!(resample_step(1.0, 48_000, 48_000), FIXED_ONE as u64);
        assert_eq!(start_offset(FIXED_ONE as u64), 0);
        // 44.1 kHz to 48 kHz: round(0.91875 * 2^32), the lead-in is on.
        assert_eq!(resample_step(1.0, 44_100, 48_000), (0.91875f64 * 4294967296.0 + 0.5) as u64);
        assert_eq!(start_offset(resample_step(1.0, 44_100, 48_000)), -FIXED_ONE);
        // An octave up at 24 kHz is step 1.0 again (the equality is on the fixed value, as in FAudio).
        assert_eq!(resample_step(2.0, 24_000, 48_000), FIXED_ONE as u64);
        assert_eq!(fixed_frac(-FIXED_ONE), 0.0);
        assert_eq!(fixed_frac(FIXED_ONE / 2 + 3 * FIXED_ONE), 0.5);
    }

    #[test]
    fn resampled_voice_has_a_silent_lead_in_and_equal_rate_has_none() {
        // 48 kHz, pitch 0: frame k is source frame k.
        let s = mono(48_000, (1..=100).map(|x| x * 100).collect());
        let mut m = Mixer::new();
        m.set_voice_filter(false);
        m.start(1, 0, &s, VoiceParams::default());
        let b = render(&mut m);
        assert!((b[0] - 100.0 / 32768.0).abs() < 1e-7 && (b[2] - 200.0 / 32768.0).abs() < 1e-7);
        // 24 kHz, pitch +1: step is exactly 1.0 as well.
        let s2 = mono(24_000, (1..=100).map(|x| x * 100).collect());
        let mut m = Mixer::new();
        m.set_voice_filter(false);
        m.start(1, 0, &s2, VoiceParams { pitch: 1.0, ..VoiceParams::default() });
        let b = render(&mut m);
        assert!((b[0] - 100.0 / 32768.0).abs() < 1e-7);
        // 24 kHz, pitch 0: step 0.5, one silent frame first: out k = lerp(src[k/2 - 1 ..]).
        let mut m = Mixer::new();
        m.set_voice_filter(false);
        m.start(1, 0, &s2, VoiceParams::default());
        let b = render(&mut m);
        assert_eq!(b[0], 0.0, "offset -1.0: silence");
        assert!((b[2] - 50.0 / 32768.0).abs() < 1e-6, "offset -0.5: halfway from silence to frame 0");
        assert!((b[4] - 100.0 / 32768.0).abs() < 1e-6, "offset 0: frame 0");
        assert!((b[6] - 150.0 / 32768.0).abs() < 1e-6);
    }

    #[test]
    fn looped_voice_is_continuous_across_the_loop_end_with_its_fraction() {
        // A 10-frame ramp, whole-sample loop, 24 kHz: after frame 9 comes frame 0 (lerp across the seam).
        let s = Sample { data: (0..10).map(|x| (x * 1000) as i16).collect::<Vec<_>>().into(), channels: 1, sample_rate: 24_000, loop_start: 0, loop_length: 0 };
        let mut m = Mixer::new();
        m.set_voice_filter(false);
        m.start(1, 0, &s, VoiceParams { looped: true, ..VoiceParams::default() });
        let b = render(&mut m);
        // out[k] is at offset -1 + k/2: out[20] = offset 9.0 -> 9000, out[21] = 9.5 -> (9000 + 0)/2, out[22] = frame 0.
        assert!((b[20 * 2] - 9000.0 / 32768.0).abs() < 1e-6);
        assert!((b[21 * 2] - 4500.0 / 32768.0).abs() < 1e-6);
        assert!(b[22 * 2].abs() < 1e-6);
        assert!((b[23 * 2] - 500.0 / 32768.0).abs() < 1e-6);
    }

    #[test]
    fn stereo_pan_blends_channels_through_the_matrix() {
        // Left channel 8192, right channel 0, 48 kHz: hard right puts half of the left channel on the right output.
        let s = Sample { data: vec![8192i16, 0].repeat(600).into(), channels: 2, sample_rate: 48_000, loop_start: 0, loop_length: 0 };
        let mut m = Mixer::new();
        m.set_voice_filter(false);
        m.start(1, 0, &s, VoiceParams { pan: 1.0, ..VoiceParams::default() });
        let b = render(&mut m);
        assert_eq!(b[0], 0.0);
        assert!((b[1] - 0.125).abs() < 1e-6, "0.25 * 0.5 (m[2])");
        // Mono at pan 0.5: left 0.5, right 1.0.
        let s = mono(48_000, vec![16384; 600]);
        let mut m = Mixer::new();
        m.set_voice_filter(false);
        m.start(1, 0, &s, VoiceParams { pan: 0.5, ..VoiceParams::default() });
        let b = render(&mut m);
        assert!((b[0] - 0.25).abs() < 1e-6 && (b[1] - 0.5).abs() < 1e-6);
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
