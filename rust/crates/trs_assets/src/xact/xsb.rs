//! The XACT sound bank reader (`Sound Bank.xsb`, plan 70, 8h1b): cues, sounds, the wave references and the volume
//! bytes. Layout as read from FAudio's `FACT_INTERNAL_ParseSoundBank` (`src/FACT_internal.c`, zlib licence, read as
//! reference; written from the format and checked against the game's 4,462-byte file), little endian:
//!
//! ```text
//! "SDBK", content version u16 (46), format version u16 (43), crc u16, last modified u64, platform u8 (1 Windows),
//! simple cue count u16, complex cue count u16, unknown u16, total align u16, wave bank count u8, sound count u16,
//! cue name length u16, unknown u16,
//! offsets s32: simple cues, complex cues, cue names, (unknown u32), variations, transitions, wave bank names,
//!              cue hash, cue name index, sounds
//! name [64]; wave bank names [64] each
//! simple cue (5 bytes): flags u8, sound offset u32
//! sound: flags u8, category u16, volume byte u8, pitch s16, priority u8, entry length u16, then
//!     simple: wave index u16, wave bank u8                  complex: track count u8 (not read here)
//!     if flags & 0x0e: rpc data length u16; if flags & 0x02: count u8 + count x rpc code u32; (flags & 0x04: per track)
//!     if flags & 0x10: dsp length u16, count u8, count x u32
//! cue name index (6 bytes each): name offset u32, unknown u16
//! ```
//!
//! Sound flags: 0x01 complex, 0x02 has RPC, 0x04 has track RPC, 0x10 has DSP. Cue flag 0x04: the cue plays one sound
//! directly (otherwise it points at a variation table). The game's bank has 104 simple cues and 104 simple sounds
//! (each with the one `Volume` RPC); complex sounds and complex cues are [`AssetError::Unsupported`] (no variation or
//! transition tables are read: the bank has none).

use super::cursor::{cstr_at, Cursor};
use super::xgs::{AudioEngineSettings, RPC_PARAMETER_VOLUME};
use crate::AssetError;
use trs_audio::xact_math::{volbyte_to_centibels, CueVolumeLaw};

pub const MAGIC: &[u8; 4] = b"SDBK";
pub const FORMAT_VERSION: u16 = 43;
pub const SOUND_FLAG_COMPLEX: u8 = 0x01;
pub const SOUND_FLAG_HAS_RPC: u8 = 0x02;
pub const SOUND_FLAG_HAS_TRACK_RPC: u8 = 0x04;
pub const SOUND_FLAG_RPC_MASK: u8 = 0x0e;
pub const SOUND_FLAG_HAS_DSP: u8 = 0x10;
pub const CUE_FLAG_SINGLE_SOUND: u8 = 0x04;

const MAX_ITEMS: usize = 1 << 16;

/// One simple sound: a single wave of a wave bank.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    /// Its offset in the file (what a cue refers to).
    pub code: u32,
    pub flags: u8,
    /// Index into the engine settings' categories.
    pub category: u16,
    pub volume_byte: u8,
    /// `read_volbyte` of `volume_byte`: XACT's hundredths of a decibel.
    pub volume_centibels: f32,
    /// Pitch in cents.
    pub pitch: i16,
    pub priority: u8,
    /// The wave (entry) index in the wave bank, and the wave bank number (into `wave_bank_names`).
    pub wave_index: u16,
    pub wave_bank: u8,
    /// The RPC codes of the sound (file offsets into the XGS file; see `AudioEngineSettings::rpc_by_code`).
    pub rpc_codes: Vec<u32>,
    pub dsp_codes: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub name: String,
    pub flags: u8,
    /// Index into `SoundBank::sounds` (found from the cue's sound offset).
    pub sound: usize,
    /// Per-cue instance limit: simple cues have none (255), as FAudio assigns them; a 255 limit never queues.
    pub instance_limit: u8,
    pub fade_in_ms: u16,
    pub fade_out_ms: u16,
    pub max_instance_behavior: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoundBank {
    pub content_version: u16,
    pub format_version: u16,
    pub platform: u8,
    pub name: String,
    pub wave_bank_names: Vec<String>,
    pub sounds: Vec<Sound>,
    pub cues: Vec<Cue>,
}

fn fixed_name(data: &[u8], off: u64) -> Result<String, AssetError> {
    let off = off as usize;
    let slot = data.get(off..off.checked_add(64).ok_or(AssetError::Truncated)?).ok_or(AssetError::Truncated)?;
    let n = slot.iter().position(|&b| b == 0).unwrap_or(64);
    Ok(String::from_utf8_lossy(&slot[..n]).into_owned())
}

impl SoundBank {
    pub fn parse(data: &[u8]) -> Result<SoundBank, AssetError> {
        let mut c = Cursor::new(data);
        if c.take(4)? != MAGIC {
            return Err(AssetError::Corrupt("not an XSB file (no SDBK magic)".into()));
        }
        let content_version = c.u16()?;
        if !matches!(content_version, 43 | 44 | 45 | 46) {
            return Err(AssetError::Unsupported(format!("XSB content version {content_version}")));
        }
        let format_version = c.u16()?;
        if format_version != FORMAT_VERSION {
            return Err(AssetError::Unsupported(format!("XSB format version {format_version}")));
        }
        c.skip(2)?; // crc
        c.skip(8)?; // last modified
        let platform = c.u8()?;
        if !matches!(platform, 0 | 1 | 3) {
            return Err(AssetError::Unsupported(format!("XSB platform {platform}")));
        }
        let simple_count = c.u16()? as usize;
        let complex_count = c.u16()? as usize;
        c.skip(2)?;
        c.skip(2)?; // total align
        let wave_bank_count = c.u8()? as usize;
        let sound_count = c.u16()? as usize;
        c.skip(2)?; // cue name length
        c.skip(2)?;
        let simple_off = c.i32()?;
        let _complex_off = c.i32()?;
        let cue_names_off = c.i32()?;
        c.skip(4)?;
        let _variation_off = c.i32()?;
        let _transition_off = c.i32()?;
        let wave_bank_names_off = c.i32()?;
        let _cue_hash_off = c.i32()?;
        let cue_name_index_off = c.i32()?;
        let sound_off = c.i32()?;
        let name = fixed_name(data, c.pos() as u64)?;

        if complex_count != 0 {
            return Err(AssetError::Unsupported("XSB complex cues (variation tables)".into()));
        }
        if sound_count > MAX_ITEMS || simple_count > MAX_ITEMS || wave_bank_count > 255 {
            return Err(AssetError::Corrupt("absurd XSB counts".into()));
        }
        let off = |v: i32, what: &str| -> Result<u64, AssetError> {
            u64::try_from(v).map_err(|_| AssetError::Corrupt(format!("XSB {what} offset {v}")))
        };

        let mut wave_bank_names = Vec::with_capacity(wave_bank_count);
        if wave_bank_count > 0 {
            let base = off(wave_bank_names_off, "wave bank names")?;
            for i in 0..wave_bank_count {
                wave_bank_names.push(fixed_name(data, base + i as u64 * 64)?);
            }
        }

        let mut sounds = Vec::with_capacity(sound_count);
        if sound_count > 0 {
            c.seek(off(sound_off, "sounds")?)?;
        }
        for _ in 0..sound_count {
            let code = c.pos() as u32;
            let flags = c.u8()?;
            let category = c.u16()?;
            let volume_byte = c.u8()?;
            let pitch = c.i16()?;
            let priority = c.u8()?;
            c.skip(2)?; // entry length
            if flags & SOUND_FLAG_COMPLEX != 0 {
                return Err(AssetError::Unsupported("XSB complex sounds (tracks and events)".into()));
            }
            let wave_index = c.u16()?;
            let wave_bank = c.u8()?;
            let mut rpc_codes = Vec::new();
            if flags & SOUND_FLAG_RPC_MASK != 0 {
                // The length counts its own two bytes (FAudio: `ptrBookmark = ptr - 2`).
                let len = c.u16()? as usize;
                let start = c.pos() - 2;
                if flags & SOUND_FLAG_HAS_RPC != 0 {
                    let n = c.u8()?;
                    for _ in 0..n {
                        rpc_codes.push(c.u32()?);
                    }
                }
                if flags & SOUND_FLAG_HAS_TRACK_RPC != 0 {
                    // A simple sound has one implicit track; FAudio reads its codes the same way.
                    let n = c.u8()?;
                    for _ in 0..n {
                        let _ = c.u32()?;
                    }
                }
                if c.pos() - start != len {
                    return Err(AssetError::Corrupt("XSB RPC data length mismatch".into()));
                }
            }
            let mut dsp_codes = Vec::new();
            if flags & SOUND_FLAG_HAS_DSP != 0 {
                c.skip(2)?;
                let n = c.u8()?;
                for _ in 0..n {
                    dsp_codes.push(c.u32()?);
                }
            }
            sounds.push(Sound {
                code,
                flags,
                category,
                volume_byte,
                volume_centibels: volbyte_to_centibels(volume_byte),
                pitch,
                priority,
                wave_index,
                wave_bank,
                rpc_codes,
                dsp_codes,
            });
        }

        let mut cues = Vec::with_capacity(simple_count);
        if simple_count > 0 {
            c.seek(off(simple_off, "simple cues")?)?;
            if cue_names_off == -1 {
                return Err(AssetError::Corrupt("XSB has cues but no names".into()));
            }
        }
        for i in 0..simple_count {
            let flags = c.u8()?;
            let sound_code = c.u32()?;
            if flags & CUE_FLAG_SINGLE_SOUND == 0 {
                return Err(AssetError::Unsupported("XSB cue with a variation table".into()));
            }
            let sound = sounds
                .iter()
                .position(|s| s.code == sound_code)
                .ok_or_else(|| AssetError::Corrupt(format!("XSB cue {i} points at no sound ({sound_code})")))?;
            let mut n = Cursor::new(data);
            n.seek(off(cue_name_index_off, "cue name index")? + i as u64 * 6)?;
            let name = cstr_at(data, n.u32()? as u64)?;
            cues.push(Cue { name, flags, sound, instance_limit: 0xff, fade_in_ms: 0, fade_out_ms: 0, max_instance_behavior: 0 });
        }

        Ok(SoundBank { content_version, format_version, platform, name, wave_bank_names, sounds, cues })
    }

    /// `SoundBank.GetCue(name)`'s lookup (`FACTSoundBank_GetCueIndex`: the first cue with that exact name).
    pub fn cue_index(&self, name: &str) -> Option<usize> {
        self.cues.iter().position(|c| c.name == name)
    }

    /// The cue's volume law: the sound's base volume and its `Volume` RPC from the engine settings. The RPC is found
    /// among the sound's RPC codes as the one whose parameter is volume; the variable list comes from the settings.
    /// `None` when the cue index is out of range or an RPC code does not resolve.
    pub fn cue_volume_law(&self, settings: &AudioEngineSettings, cue: usize) -> Option<CueVolumeLaw> {
        let sound = &self.sounds[self.cues.get(cue)?.sound];
        let mut curve = None;
        let mut volume_variable = settings.variable_index("Volume")?;
        for &code in &sound.rpc_codes {
            let rpc = settings.rpc_by_code(code)?;
            if rpc.parameter == RPC_PARAMETER_VOLUME {
                volume_variable = rpc.variable as usize;
                curve = Some(rpc.curve.clone());
            }
        }
        Some(CueVolumeLaw {
            variables: settings.variables.clone(),
            volume_variable,
            // A simple cue's track has no volume of its own: sound.volume + 0.
            base_centibels: sound.volume_centibels,
            curve,
        })
    }

    /// The gain a cue plays at for a value of its `Volume` variable (the plan's `cue_gain`): see
    /// [`CueVolumeLaw::gain_for`].
    pub fn cue_gain(&self, settings: &AudioEngineSettings, cue: usize, volume: f32) -> Option<f32> {
        Some(self.cue_volume_law(settings, cue)?.gain_for(volume))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xact::xgs::tests::tiny_xgs;

    /// A tiny sound bank: 2 simple cues over 2 simple sounds, one wave bank, the sounds carrying the tiny XGS's RPC.
    fn tiny_xsb(rpc_code: u32) -> Vec<u8> {
        let mut v = vec![0u8; 0];
        v.extend_from_slice(b"SDBK");
        v.extend_from_slice(&46u16.to_le_bytes());
        v.extend_from_slice(&43u16.to_le_bytes());
        v.extend_from_slice(&[0, 0]);
        v.extend_from_slice(&[0; 8]);
        v.push(1);
        v.extend_from_slice(&2u16.to_le_bytes()); // simple
        v.extend_from_slice(&0u16.to_le_bytes()); // complex
        v.extend_from_slice(&[0, 0]);
        v.extend_from_slice(&[0, 0]);
        v.push(1); // wave banks
        v.extend_from_slice(&2u16.to_le_bytes()); // sounds
        v.extend_from_slice(&[0, 0, 0, 0]);
        let hdr_offsets_at = v.len();
        v.extend_from_slice(&[0u8; 4 * 10]); // patched below
        let name_at = v.len();
        v.extend_from_slice(&[0u8; 64]);
        v[name_at..name_at + 4].copy_from_slice(b"Bank");
        let wb_at = v.len();
        v.extend_from_slice(&[0u8; 64]);
        v[wb_at..wb_at + 9].copy_from_slice(b"Wave Bank");
        let sounds_at = v.len();
        let mut sound_codes = Vec::new();
        for (wave, vol) in [(5u16, 90u8), (6, 255)] {
            sound_codes.push(v.len() as u32);
            v.push(2); // flags: has RPC
            v.extend_from_slice(&1u16.to_le_bytes());
            v.push(vol);
            v.extend_from_slice(&0i16.to_le_bytes());
            v.push(0);
            v.extend_from_slice(&19u16.to_le_bytes());
            v.extend_from_slice(&wave.to_le_bytes());
            v.push(0);
            v.extend_from_slice(&7u16.to_le_bytes());
            v.push(1);
            v.extend_from_slice(&rpc_code.to_le_bytes());
        }
        let cues_at = v.len();
        for code in &sound_codes {
            v.push(4);
            v.extend_from_slice(&code.to_le_bytes());
        }
        let idx_at = v.len();
        let names_at = idx_at + 12;
        v.extend_from_slice(&(names_at as u32).to_le_bytes());
        v.extend_from_slice(&0xffffu16.to_le_bytes());
        v.extend_from_slice(&((names_at + 8) as u32).to_le_bytes());
        v.extend_from_slice(&0xffffu16.to_le_bytes());
        v.extend_from_slice(b"Music_1\0Music_2\0");
        // offsets: simple, complex, cue names, (u32 unknown), variations, transitions, wave bank names, hash, name
        // index, sounds
        let offs: [i32; 10] =
            [cues_at as i32, -1, names_at as i32, -1, -1, -1, wb_at as i32, -1, idx_at as i32, sounds_at as i32];
        for (i, o) in offs.iter().enumerate() {
            v[hdr_offsets_at + i * 4..hdr_offsets_at + i * 4 + 4].copy_from_slice(&o.to_le_bytes());
        }
        v
    }

    #[test]
    fn parses_a_hand_built_bank_and_derives_the_law() {
        let xgs = tiny_xgs();
        let settings = AudioEngineSettings::parse(&xgs).unwrap();
        let rpc_code = settings.rpcs[0].code;
        let bank = SoundBank::parse(&tiny_xsb(rpc_code)).unwrap();
        assert_eq!(bank.name, "Bank");
        assert_eq!(bank.wave_bank_names, ["Wave Bank"]);
        assert_eq!(bank.cues.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Music_1", "Music_2"]);
        assert_eq!(bank.cue_index("Music_2"), Some(1));
        assert_eq!(bank.cue_index("Music_3"), None);
        assert_eq!((bank.sounds[0].wave_index, bank.sounds[1].wave_index), (5, 6));
        assert_eq!(bank.sounds[0].rpc_codes, [rpc_code]);
        // Byte 90 at Volume 1: -1194.09 + 600 cB; byte 255 at Volume 0: 601.08 - 2500 cB.
        let g = bank.cue_gain(&settings, 0, 1.0).unwrap();
        assert!((g - 10f32.powf((-1194.09 + 600.0) / 2000.0)).abs() < 1e-3, "{g}");
        let g = bank.cue_gain(&settings, 1, 0.0).unwrap();
        assert!((g - 10f32.powf((601.08 - 2500.0) / 2000.0)).abs() < 1e-3, "{g}");
        assert!(bank.cue_gain(&settings, 9, 0.0).is_none());
        // A sound whose RPC code does not resolve has no law.
        let bank = SoundBank::parse(&tiny_xsb(12345)).unwrap();
        assert!(bank.cue_volume_law(&settings, 0).is_none());
    }

    #[test]
    fn bad_input_is_an_error_not_a_panic() {
        let good = tiny_xsb(1);
        assert!(matches!(SoundBank::parse(b"SD"), Err(AssetError::Truncated)));
        let mut v = good.clone();
        v[1] = b'X';
        assert!(matches!(SoundBank::parse(&v), Err(AssetError::Corrupt(_))));
        for cut in 0..good.len() - 1 {
            assert!(SoundBank::parse(&good[..cut]).is_err(), "cut {cut}");
        }
        // A complex cue count is unsupported, not misread.
        let mut v = good.clone();
        v[4 + 2 + 2 + 2 + 8 + 1 + 2] = 1;
        assert!(matches!(SoundBank::parse(&v), Err(AssetError::Unsupported(_))));
    }

    fn real_files() -> Option<(Vec<u8>, Vec<u8>)> {
        let root = crate::AssetRoot::find().ok()?;
        let dir = root.content_dir();
        let xsb = std::fs::read(dir.join("Sound Bank.xsb")).ok()?;
        let xgs = std::fs::read(dir.join("TerrariaMusic.xgs")).ok()?;
        Some((xsb, xgs))
    }

    /// The game's real 4,462-byte bank and 489-byte settings (skipped when the install is absent).
    #[test]
    fn real_sound_bank() {
        let Some((xsb, xgs)) = real_files() else {
            eprintln!("skipped: no Content/ files");
            return;
        };
        assert_eq!(xsb.len(), 4462);
        let bank = SoundBank::parse(&xsb).unwrap();
        let settings = AudioEngineSettings::parse(&xgs).unwrap();
        assert_eq!((bank.content_version, bank.format_version, bank.platform), (46, 43, 1));
        assert_eq!(bank.name, "Sound Bank");
        assert_eq!(bank.wave_bank_names, ["Wave Bank"]);
        assert_eq!((bank.sounds.len(), bank.cues.len()), (104, 104));
        // The cues are stored in hash order, not name order: `Music_N` is found by name. Its wave is wave N-1 except
        // for these (a permutation of 0..103, each wave once): Music_1 -> 2, Music_3 -> 0, Music_4 -> 11 and
        // Music_5..Music_12 -> N-2. (A live wiring that took wave N-1 would play the wrong tracks.)
        let mut seen = [false; 104];
        let mut exceptions = Vec::new();
        for n in 1..=104usize {
            let cue_i = bank.cue_index(&format!("Music_{n}")).unwrap();
            let cue = &bank.cues[cue_i];
            assert_eq!(cue.flags & CUE_FLAG_SINGLE_SOUND, CUE_FLAG_SINGLE_SOUND);
            assert_eq!((cue.instance_limit, cue.fade_in_ms, cue.fade_out_ms, cue.max_instance_behavior), (255, 0, 0, 0));
            let s = &bank.sounds[cue.sound];
            assert_eq!((s.flags, s.category, s.volume_byte, s.pitch, s.priority, s.wave_bank), (2, 1, 90, 0, 0, 0));
            assert!(!std::mem::replace(&mut seen[s.wave_index as usize], true));
            if s.wave_index as usize != n - 1 {
                exceptions.push((n, s.wave_index));
            }
            assert!(s.dsp_codes.is_empty());
            // Its single RPC is the XGS's Volume curve: no release-time RPC, so `Stop(AsAuthored)` is immediate.
            assert_eq!(s.rpc_codes.len(), 1);
            let rpc = settings.rpc_by_code(s.rpc_codes[0]).unwrap();
            assert_eq!(settings.variables[rpc.variable as usize].name, "Volume");
            assert_eq!(rpc.parameter, RPC_PARAMETER_VOLUME);
        }
        assert!(seen.iter().all(|&x| x));
        assert_eq!(
            exceptions,
            [(1, 2), (3, 0), (4, 11), (5, 3), (6, 4), (7, 5), (8, 6), (9, 7), (10, 8), (11, 9), (12, 10)]
        );
        // The category of every sound is `Default` (index 1), whose volume FAudio never applies.
        assert_eq!(settings.categories[1].name, "Default");
        // The law's end points: byte 90 (-1194.09 cB) with the curve's -2500 and +600 cB.
        let law = bank.cue_volume_law(&settings, 0).unwrap();
        let hi = law.gain_for(1.0);
        let lo = law.gain_for(0.0);
        assert!((hi - 0.5040).abs() < 1e-3, "{hi}");
        assert!((lo - 0.01418).abs() < 1e-4, "{lo}");
        assert_eq!(law.initial_gain(), lo, "Volume starts at 0 in the settings");
        // The volume variable accepts a cue set and a clamped value.
        assert_eq!(bank.cue_gain(&settings, 103, 3.0), Some(hi));
        assert_eq!(bank.cue_index("Music_104"), Some(103));
    }
}
