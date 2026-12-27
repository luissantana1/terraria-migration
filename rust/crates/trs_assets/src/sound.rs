//! `SoundEffect`: a WAVEFORMATEX header and the sample data. Terraria's sound effects are 16-bit PCM; playback is
//! step 8 (audio), this only decodes.

use crate::xnb::{Reader, Xnb};
use crate::AssetError;

const WAVE_FORMAT_PCM: u16 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub sample_rate: u32,
    pub channels: u16,
    /// Interleaved samples.
    pub samples: Vec<i16>,
    /// Loop region in samples per channel.
    pub loop_start: i32,
    pub loop_length: i32,
}

impl Sound {
    pub fn from_xnb(file: &[u8]) -> Result<Self, AssetError> {
        let x = Xnb::parse(file)?;
        let (name, mut r) = x.primary()?;
        if name != "SoundEffectReader" {
            return Err(AssetError::WrongType { expected: "SoundEffectReader", found: name.to_string() });
        }
        let fmt_len = r.u32()? as usize;
        let fmt = r.bytes(fmt_len)?;
        let mut f = Reader::new(fmt);
        let tag = f.u16()?;
        let channels = f.u16()?;
        let sample_rate = f.u32()?;
        let _avg = f.u32()?;
        let _align = f.u16()?;
        let bits = f.u16()?;
        if tag != WAVE_FORMAT_PCM || bits != 16 {
            return Err(AssetError::Unsupported(format!("sound format {tag}, {bits} bits")));
        }
        if channels == 0 || channels > 8 {
            return Err(AssetError::Corrupt(format!("{channels} channels")));
        }
        let n = r.u32()? as usize;
        let data = r.bytes(n)?;
        let samples = data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let loop_start = r.i32()?;
        let loop_length = r.i32()?;
        let _duration_ms = r.i32()?;
        Ok(Self { sample_rate, channels, samples, loop_start, loop_length })
    }

    /// A `.wav` of a mod: 16-bit PCM.
    pub fn from_wav(file: &[u8]) -> Result<Self, AssetError> {
        let mut r = Reader::new(file);
        if r.bytes(4)? != b"RIFF" || r.u32().is_err() || r.bytes(4)? != b"WAVE" {
            return Err(AssetError::Unsupported("no wave file (.wav)".into()));
        }
        let mut form = None;
        loop {
            let (name, n) = (r.bytes(4)?, r.u32()? as usize);
            let part = r.bytes(n)?;
            // Parts of an odd length have a byte more.
            if n % 2 == 1 {
                let _ = r.bytes(1);
            }
            match (name, form) {
                (b"fmt ", _) => {
                    let mut f = Reader::new(part);
                    let (tag, channels, sample_rate) = (f.u16()?, f.u16()?, f.u32()?);
                    let (_, _, bits) = (f.u32()?, f.u16()?, f.u16()?);
                    // 0xFFFE: the kind stands further back, as many programs write it.
                    let tag = if tag == 0xFFFE { f.bytes(8).and_then(|_| f.u16())? } else { tag };
                    if tag != WAVE_FORMAT_PCM || bits != 16 {
                        return Err(AssetError::Unsupported(format!("sound format {tag}, {bits} bits: it must be 16-bit PCM")));
                    }
                    if !(1..=2).contains(&channels) || !(8000..=192_000).contains(&sample_rate) {
                        return Err(AssetError::Unsupported(format!("{channels} channels, {sample_rate} a second")));
                    }
                    form = Some((channels, sample_rate));
                }
                (b"data", Some((channels, sample_rate))) => {
                    let samples: Vec<i16> = part.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                    return Ok(Self { sample_rate, channels, loop_start: 0, loop_length: (samples.len() / channels as usize) as i32, samples });
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xnb::build_uncompressed;

    fn sound(tag: u16, bits: u16) -> Vec<u8> {
        let mut o = vec![1];
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&tag.to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&44100u32.to_le_bytes());
        fmt.extend_from_slice(&88200u32.to_le_bytes());
        fmt.extend_from_slice(&2u16.to_le_bytes());
        fmt.extend_from_slice(&bits.to_le_bytes());
        fmt.extend_from_slice(&0u16.to_le_bytes());
        o.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        o.extend(fmt);
        o.extend_from_slice(&6u32.to_le_bytes());
        for s in [1i16, -2, 300] {
            o.extend_from_slice(&s.to_le_bytes());
        }
        for v in [0i32, 3, 0] {
            o.extend_from_slice(&v.to_le_bytes());
        }
        build_uncompressed(&["SoundEffectReader"], &o)
    }

    #[test]
    fn a_wav() {
        let mut f = b"RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0fmt \x10\0\0\0\x01\0\x02\0".to_vec();
        f.extend(22050u32.to_le_bytes());
        f.extend(88200u32.to_le_bytes());
        f.extend([4, 0, 16, 0]);
        f.extend(b"data\x08\0\0\0\x01\0\xfe\xff\x03\0\x04\0");
        let s = Sound::from_wav(&f).unwrap();
        assert_eq!((s.sample_rate, s.channels, s.loop_length), (22050, 2, 2));
        assert_eq!(s.samples, [1, -2, 3, 4]);
        assert!((0..f.len()).all(|n| Sound::from_wav(&f[..n]).is_err()));
    }

    #[test]
    fn pcm16() {
        let s = Sound::from_xnb(&sound(1, 16)).unwrap();
        assert_eq!((s.sample_rate, s.channels), (44100, 1));
        assert_eq!(s.samples, [1, -2, 300]);
        assert_eq!((s.loop_start, s.loop_length), (0, 3));
    }

    #[test]
    fn adpcm_is_unsupported() {
        assert!(matches!(Sound::from_xnb(&sound(2, 4)), Err(AssetError::Unsupported(_))));
    }
}
