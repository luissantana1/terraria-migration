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
