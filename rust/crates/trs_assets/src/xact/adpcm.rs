//! MS-ADPCM block decoder (plan 70, 8h1c; decision a: hand-written, no dependency, checked bit-exact against `ffmpeg`
//! as a reference tool only). The wave bank's music is all MS-ADPCM, 2 channels, 140-byte blocks of 128 frames.
//!
//! Block layout (`channels` 1 or 2; the header holds all channels in turn): one predictor byte per channel (index
//! into the 7 coefficient pairs), one little-endian i16 delta per channel, one i16 `sample1` per channel, one i16
//! `sample2` per channel. Then 4-bit nibbles: stereo packs the left channel in the high nibble and the right in the
//! low nibble of each byte; mono takes the high nibble first. The output starts with `sample2`, then `sample1`, then one
//! decoded frame per nibble pair, so a block gives `(block bytes / channels - 7) * 2 + 2` frames.
//!
//! Per nibble `n` (unsigned 0..15, signed value `s = n - 16 * (n >= 8)`): `predict = (s1 * c1 + s2 * c2) / 256`
//! (C integer division, truncating toward zero), `sample = clamp(predict + s * delta, -32768, 32767)`,
//! `delta = clamp((ADAPT[n] * delta) >> 8, 16, i32::MAX / 768)`, `s2 = s1`, `s1 = sample`. The delta that predicts a sample is the one
//! before the update.

/// The coefficient pairs (`c1`, `c2`), in 1/256 units.
pub const COEFF1: [i32; 7] = [256, 512, 0, 192, 240, 460, 392];
pub const COEFF2: [i32; 7] = [0, -256, 0, 64, 0, -208, -232];
/// The delta adaptation table, indexed by the unsigned nibble.
pub const ADAPT: [i32; 16] = [230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230];

/// Upper bound of the delta (`i32::MAX / 768`, as ffmpeg: only a corrupt stream reaches it; it keeps every product
/// below i32 overflow).
pub const DELTA_MAX: i32 = i32::MAX / 768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdpcmError {
    /// Only mono and stereo are decoded.
    Channels(usize),
    /// The block is shorter than its header (`7 * channels` bytes).
    ShortBlock,
    /// A predictor index above 6.
    BadPredictor(u8),
    /// The output slice is smaller than `frames * channels`.
    OutputTooSmall,
}

impl std::fmt::Display for AdpcmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AdpcmError::Channels(c) => write!(f, "adpcm: {c} channels not supported"),
            AdpcmError::ShortBlock => f.write_str("adpcm: block shorter than its header"),
            AdpcmError::BadPredictor(p) => write!(f, "adpcm: predictor index {p} above 6"),
            AdpcmError::OutputTooSmall => f.write_str("adpcm: output buffer too small"),
        }
    }
}

impl std::error::Error for AdpcmError {}

/// Frames one block of `block_bytes` decodes to (0 when it is too short or `channels` is 0).
pub fn frames_per_block(block_bytes: usize, channels: usize) -> usize {
    if channels == 0 || block_bytes < 7 * channels {
        return 0;
    }
    // Every data byte holds two nibbles, one frame per nibble per channel.
    (block_bytes - 7 * channels) * 2 / channels + 2
}

#[derive(Clone, Copy)]
struct Chan {
    c1: i32,
    c2: i32,
    delta: i32,
    s1: i32,
    s2: i32,
}

impl Chan {
    #[inline]
    fn step(&mut self, nibble: u8) -> i16 {
        let n = nibble as i32;
        let signed = if n >= 8 { n - 16 } else { n };
        let predict = (self.s1 * self.c1 + self.s2 * self.c2) / 256;
        let sample = (predict + signed * self.delta).clamp(-32768, 32767);
        self.delta = ((ADAPT[n as usize] * self.delta) >> 8).clamp(16, DELTA_MAX);
        self.s2 = self.s1;
        self.s1 = sample;
        sample as i16
    }
}

#[inline]
fn le16(b: &[u8], at: usize) -> i32 {
    i16::from_le_bytes([b[at], b[at + 1]]) as i32
}

/// Decode one block into interleaved `i16` frames (`out[..frames * channels]`); returns the frame count.
/// No allocation. A trailing partial byte pair cannot occur (every byte is a whole frame for stereo; mono uses both
/// nibbles of every byte).
pub fn decode_block(block: &[u8], channels: usize, out: &mut [i16]) -> Result<usize, AdpcmError> {
    if channels != 1 && channels != 2 {
        return Err(AdpcmError::Channels(channels));
    }
    if block.len() < 7 * channels {
        return Err(AdpcmError::ShortBlock);
    }
    let frames = frames_per_block(block.len(), channels);
    if out.len() < frames * channels {
        return Err(AdpcmError::OutputTooSmall);
    }
    let mut ch = [Chan { c1: 0, c2: 0, delta: 0, s1: 0, s2: 0 }; 2];
    for (c, st) in ch.iter_mut().enumerate().take(channels) {
        let p = block[c];
        if p > 6 {
            return Err(AdpcmError::BadPredictor(p));
        }
        st.c1 = COEFF1[p as usize];
        st.c2 = COEFF2[p as usize];
        st.delta = le16(block, channels + 2 * c);
        st.s1 = le16(block, 3 * channels + 2 * c);
        st.s2 = le16(block, 5 * channels + 2 * c);
    }
    let mut o = 0usize;
    // sample2 frame, then sample1 frame.
    for c in 0..channels {
        out[c] = ch[c].s2 as i16;
    }
    o += channels;
    for c in 0..channels {
        out[o + c] = ch[c].s1 as i16;
    }
    o += channels;
    let data = &block[7 * channels..];
    if channels == 2 {
        for &byte in data {
            out[o] = ch[0].step(byte >> 4);
            out[o + 1] = ch[1].step(byte & 15);
            o += 2;
        }
    } else {
        for &byte in data {
            out[o] = ch[0].step(byte >> 4);
            out[o + 1] = ch[0].step(byte & 15);
            o += 2;
        }
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stereo block header: predictors, deltas, sample1s, sample2s, then the data bytes.
    fn stereo(pred: [u8; 2], delta: [i16; 2], s1: [i16; 2], s2: [i16; 2], data: &[u8]) -> Vec<u8> {
        let mut b = vec![pred[0], pred[1]];
        for v in delta.iter().chain(s1.iter()).chain(s2.iter()) {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(data);
        b
    }

    fn dec(block: &[u8], ch: usize) -> Vec<i16> {
        let mut out = vec![0i16; frames_per_block(block.len(), ch) * ch];
        let n = decode_block(block, ch, &mut out).unwrap();
        assert_eq!(n * ch, out.len());
        out
    }

    #[test]
    fn frame_counts() {
        assert_eq!(frames_per_block(140, 2), 128);
        assert_eq!(frames_per_block(14, 2), 2);
        assert_eq!(frames_per_block(13, 2), 0);
        assert_eq!(frames_per_block(70, 1), 128);
    }

    #[test]
    fn hand_computed_stereo() {
        // predictor 0 (c1 256, c2 0), delta 16, s1 1000, s2 500; bytes 0x7F then 0x00.
        // L: 1000 + 7*16 = 1112 (delta 614*16>>8 = 38); then nibble 0: 1112 (delta 230*38>>8 = 34).
        // R: 1000 - 16 = 984 (delta 230*16>>8 = 14 -> floor 16); then nibble 0: 984 (delta 16).
        let b = stereo([0, 0], [16, 16], [1000, 1000], [500, 500], &[0x7F, 0x00]);
        assert_eq!(dec(&b, 2), vec![500, 500, 1000, 1000, 1112, 984, 1112, 984]);
    }

    #[test]
    fn clamping_and_extremes() {
        // L: s1 32000 delta 4000 nibble 7 -> 60000 clamps to 32767. R: s1 -32000, nibble 8 (-8) -> -64000 -> -32768.
        let b = stereo([0, 0], [4000, 4000], [32000, -32000], [0, 0], &[0x78]);
        assert_eq!(dec(&b, 2), vec![0, 0, 32000, -32000, 32767, -32768]);
        // Next: the clamped value is the next s1. nibble 7 again on L: delta 614*4000>>8 = 9593 -> clamps again;
        // R nibble 8: delta 768*4000>>8 = 12000 -> -32768 - 96000 clamps.
        let b = stereo([0, 0], [4000, 4000], [32000, -32000], [0, 0], &[0x78, 0x78]);
        let o = dec(&b, 2);
        assert_eq!(&o[6..], &[32767, -32768]);
    }

    #[test]
    fn delta_floor_and_growth() {
        // Nibble 0 shrinks delta 230/256 each step: 100 -> 89 -> 79 -> ... never below 16.
        let data = vec![0x00u8; 60];
        let b = stereo([0, 0], [100, 100], [0, 0], [0, 0], &data);
        let o = dec(&b, 2);
        assert!(o.iter().all(|&s| s == 0));
        // Nibble 15 (-1) with delta 16 and a flat signal walks down by exactly the running delta: -16, then
        // delta = 230*16>>8 = 14 -> floor 16, so -16 each time.
        let b = stereo([0, 0], [16, 16], [0, 0], [0, 0], &[0xFF, 0xFF, 0xFF]);
        let o = dec(&b, 2);
        // predictor 0 predicts s1 (256/256), so it steps by -16 from the previous sample.
        assert_eq!(&o[4..], &[-16, -16, -32, -32, -48, -48]);
        // Nibble 8 (-8) grows the delta by 768/256 = x3: 16 -> 48 -> 144.
        let b = stereo([0, 0], [16, 16], [0, 0], [0, 0], &[0x88, 0x88]);
        let o = dec(&b, 2);
        assert_eq!(&o[4..], &[-128, -128, -128 - 8 * 48, -128 - 8 * 48]);
    }

    #[test]
    fn predictors_and_truncation() {
        // Predictor 1 (512, -256): s1 100, s2 40 -> (51200 - 10240) / 256 = 160, nibble 0.
        let b = stereo([1, 1], [16, 16], [100, 100], [40, 40], &[0x00]);
        assert_eq!(&dec(&b, 2)[4..], &[160, 160]);
        // Predictor 3 (192, 64): s1 -1 -> -192/256 truncates toward zero to 0 (a shift would give -1).
        let b = stereo([3, 3], [16, 16], [-1, 1], [0, 0], &[0x00]);
        assert_eq!(&dec(&b, 2)[4..], &[0, 0]);
        // Each of the 7 pairs on s1 = 1000, s2 = -400, nibble 0.
        for p in 0..7u8 {
            let b = stereo([p, p], [16, 16], [1000, 1000], [-400, -400], &[0x00]);
            let want = ((1000 * COEFF1[p as usize] - 400 * COEFF2[p as usize]) / 256) as i16;
            assert_eq!(&dec(&b, 2)[4..], &[want, want]);
        }
    }

    #[test]
    fn mono_order_and_errors() {
        // Mono: header 7 bytes (predictor, delta, s1, s2), high nibble first.
        let mut b = vec![0u8];
        for v in [16i16, 100, 50] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.push(0x12);
        assert_eq!(dec(&b, 1), vec![50, 100, 116, 148]);
        let mut out = [0i16; 8];
        assert_eq!(decode_block(&b, 3, &mut out), Err(AdpcmError::Channels(3)));
        assert_eq!(decode_block(&b[..5], 1, &mut out), Err(AdpcmError::ShortBlock));
        let mut bad = b.clone();
        bad[0] = 7;
        assert_eq!(decode_block(&bad, 1, &mut out), Err(AdpcmError::BadPredictor(7)));
        assert_eq!(decode_block(&b, 1, &mut out[..3]), Err(AdpcmError::OutputTooSmall));
    }

    /// Bit-exact against `ffmpeg` (reference tool only): real blocks of the wave bank wrapped as a WAV, plus an
    /// all-nibble synthetic block. Skips when ffmpeg or the bank is absent. Temp files go in the OS temp dir.
    #[test]
    fn matches_ffmpeg() {
        use crate::xact::xwb::WaveBank;
        use crate::xact::{FileReadAt, ReadAt};
        let mut blocks: Vec<Vec<u8>> = Vec::new();
        // Synthetic: every byte value, several predictors and deltas.
        for p in 0..7u8 {
            let data: Vec<u8> = (0..126u32).map(|i| ((i * 37 + p as u32 * 11) & 255) as u8).collect();
            blocks.push(stereo([p, 6 - p], [16 + 300 * p as i16, 900], [1234 * p as i16, -2222], [-500, 700 * p as i16], &data));
        }
        if let Ok(root) = crate::AssetRoot::find() {
            let path = root.content_dir().join("Wave Bank.xwb");
            if path.exists() {
                let src = FileReadAt::open(&path).unwrap();
                let bank = WaveBank::open(&src).unwrap();
                for idx in [0usize, 1, 50, 103] {
                    let e = bank.entries[idx];
                    let total = e.adpcm_blocks();
                    for first in [0u32, 1000.min(total - 8), total - 8] {
                        let (off, len) = e.adpcm_block_range(first, 8).unwrap();
                        let mut buf = vec![0u8; len as usize];
                        bank.read_range(&src as &dyn ReadAt, idx, off as u64, &mut buf).unwrap();
                        blocks.extend(buf.chunks(140).map(|c| c.to_vec()));
                    }
                }
            } else {
                eprintln!("matches_ffmpeg: no Wave Bank.xwb, synthetic blocks only");
            }
        }
        let Some(want) = ffmpeg_decode(&blocks) else {
            eprintln!("skipped: no usable ffmpeg");
            return;
        };
        let mut got: Vec<i16> = Vec::new();
        for b in &blocks {
            got.extend(dec(b, 2));
        }
        assert_eq!(got.len(), want.len());
        let bad = got.iter().zip(&want).position(|(a, b)| a != b);
        if let Some(i) = bad {
            eprintln!("block {} frame {} ch {}: got {:?} want {:?}", i / 256, (i % 256) / 2, i % 2, &got[i.saturating_sub(6)..i + 2], &want[i.saturating_sub(6)..i + 2]);
        }
        assert_eq!(bad, None, "first differing sample (of {})", got.len());
    }

    /// Wrap 140-byte stereo blocks as a WAV (format 2, 7 coefficient pairs), run `ffmpeg -f s16le`, return samples.
    fn ffmpeg_decode(blocks: &[Vec<u8>]) -> Option<Vec<i16>> {
        let mut data = Vec::new();
        for b in blocks {
            assert_eq!(b.len(), 140);
            data.extend_from_slice(b);
        }
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&2u16.to_le_bytes()); // WAVE_FORMAT_ADPCM
        fmt.extend_from_slice(&2u16.to_le_bytes());
        fmt.extend_from_slice(&44100u32.to_le_bytes());
        fmt.extend_from_slice(&(44100u32 * 140 / 128).to_le_bytes());
        fmt.extend_from_slice(&140u16.to_le_bytes());
        fmt.extend_from_slice(&4u16.to_le_bytes());
        fmt.extend_from_slice(&32u16.to_le_bytes()); // cbSize
        fmt.extend_from_slice(&128u16.to_le_bytes()); // samples per block
        fmt.extend_from_slice(&7u16.to_le_bytes());
        for i in 0..7 {
            fmt.extend_from_slice(&(COEFF1[i] as i16).to_le_bytes());
            fmt.extend_from_slice(&(COEFF2[i] as i16).to_le_bytes());
        }
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&((4 + 8 + fmt.len() + 8 + data.len()) as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        wav.extend_from_slice(&fmt);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
        wav.extend_from_slice(&data);
        let dir = std::env::temp_dir().join(format!("trs_adpcm_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok()?;
        let input = dir.join("in.wav");
        let output = dir.join("out.raw");
        std::fs::write(&input, &wav).ok()?;
        let st = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-i"])
            .arg(&input)
            .args(["-f", "s16le", "-acodec", "pcm_s16le"])
            .arg(&output)
            .stdin(std::process::Stdio::null())
            .status()
            .ok()?;
        let raw = if st.success() { std::fs::read(&output).ok() } else { None };
        let _ = std::fs::remove_dir_all(&dir);
        let raw = raw?;
        Some(raw.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect())
    }
}
