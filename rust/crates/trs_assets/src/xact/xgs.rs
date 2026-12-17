//! The XACT global settings reader (`TerrariaMusic.xgs`, plan 70, 8h1b): categories, variables and runtime parameter
//! controls (RPCs). Layout as read from FAudio's `FACT_INTERNAL_ParseAudioEngine` (`src/FACT_internal.c`, zlib licence,
//! read as reference; this code is written from the format and checked against the game's 489-byte file), little endian:
//!
//! ```text
//! "XGSF", content version u16 (46), format version u16 (42; plan 70's scope text had the two names the other way
//! round), crc u16, last modified u64, platform u8 (3 Windows, 7 Xbox),
//! counts u16: categories, variables, blob1, blob2, rpcs, dsp presets, dsp parameters,
//! offsets u32: categories, variables, blob1, category name index, blob2, variable name index, category names,
//!              variable names, rpcs, dsp presets, dsp parameters
//! category (10 bytes): instance limit u8, fade in ms u16, fade out ms u16, max-instance behaviour u8 (>> 3),
//!              parent u16 (0xFFFF none), volume byte u8, visibility u8
//! variable (13 bytes): accessibility u8, initial f32, min f32, max f32
//! rpc: variable u16, point count u8, parameter u16, points (x f32, y f32, type u8)*
//! name index entries (6 bytes): name offset u32, unknown u16
//! ```
//!
//! An RPC is identified by its file offset (the sound bank refers to it by that "code"). DSP presets are counted but
//! not read (the game's file has none; [`AudioEngineSettings::dsp_preset_count`] says so and a non-zero count is
//! `Unsupported`).

use super::cursor::{cstr_at, Cursor};
use crate::AssetError;
use trs_audio::xact_math::{centibels_to_amplitude, volbyte_to_centibels, RpcCurve, RpcPoint, RpcPointType, XactVariable};

pub const MAGIC: &[u8; 4] = b"XGSF";
/// The content version FAudio calls `FACT_CONTENT_VERSION` (and the game's file carries).
pub const CONTENT_VERSION: u16 = 46;
/// The second version field (FAudio's `tool != 42` check).
pub const FORMAT_VERSION: u16 = 42;

/// `RPC_PARAMETER_*`: what the curve controls. Values at or above `COUNT` are DSP parameters.
pub const RPC_PARAMETER_VOLUME: u16 = 0;
pub const RPC_PARAMETER_PITCH: u16 = 1;
pub const RPC_PARAMETER_REVERB_SEND: u16 = 2;
pub const RPC_PARAMETER_FILTER_FREQUENCY: u16 = 3;
pub const RPC_PARAMETER_FILTER_Q: u16 = 4;
pub const RPC_PARAMETER_COUNT: u16 = 5;

const MAX_ITEMS: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    pub name: String,
    pub instance_limit: u8,
    pub fade_in_ms: u16,
    pub fade_out_ms: u16,
    /// `maxInstanceBehavior`: 0 fail, 1 queue, 2 replace oldest, 3 replace quietest, 4 replace lowest priority.
    pub max_instance_behavior: u8,
    /// 0xFFFF for none.
    pub parent: u16,
    pub volume_byte: u8,
    /// `volume_byte` as XACT's centibels, and as an amplitude. FAudio keeps `currentVolume` at 1.0 and does not apply
    /// this unless the host calls `AudioCategory.SetVolume` (the game does not).
    pub volume_centibels: f32,
    pub volume_amplitude: f32,
    pub visibility: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rpc {
    /// The file offset of this RPC; sounds list RPCs by this code.
    pub code: u32,
    /// Index into [`AudioEngineSettings::variables`].
    pub variable: u16,
    pub parameter: u16,
    pub curve: RpcCurve,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioEngineSettings {
    pub content_version: u16,
    pub format_version: u16,
    pub platform: u8,
    pub categories: Vec<Category>,
    pub variables: Vec<XactVariable>,
    pub rpcs: Vec<Rpc>,
    pub dsp_preset_count: u16,
}

impl AudioEngineSettings {
    pub fn parse(data: &[u8]) -> Result<AudioEngineSettings, AssetError> {
        let mut c = Cursor::new(data);
        if c.take(4)? != MAGIC {
            return Err(AssetError::Corrupt("not an XGS file (no XGSF magic)".into()));
        }
        let content_version = c.u16()?;
        if !matches!(content_version, 43 | 44 | 45 | 46) {
            return Err(AssetError::Unsupported(format!("XGS content version {content_version}")));
        }
        let format_version = c.u16()?;
        if format_version != FORMAT_VERSION {
            return Err(AssetError::Unsupported(format!("XGS format version {format_version}")));
        }
        c.skip(2)?; // crc
        c.skip(8)?; // last modified
        let platform = c.u8()?;
        if platform != 3 && platform != 7 {
            return Err(AssetError::Unsupported(format!("XGS platform {platform}")));
        }
        let category_count = c.u16()? as usize;
        let variable_count = c.u16()? as usize;
        let _blob1_count = c.u16()?;
        let _blob2_count = c.u16()?;
        let rpc_count = c.u16()? as usize;
        let dsp_preset_count = c.u16()?;
        let _dsp_parameter_count = c.u16()?;
        let category_off = c.u32()?;
        let variable_off = c.u32()?;
        let _blob1_off = c.u32()?;
        let category_name_index_off = c.u32()?;
        let _blob2_off = c.u32()?;
        let variable_name_index_off = c.u32()?;
        let _category_names_off = c.u32()?;
        let _variable_names_off = c.u32()?;
        let rpc_off = c.u32()?;
        if category_count > MAX_ITEMS || variable_count > MAX_ITEMS || rpc_count > MAX_ITEMS {
            return Err(AssetError::Corrupt("absurd XGS counts".into()));
        }
        if dsp_preset_count != 0 {
            return Err(AssetError::Unsupported("XGS DSP presets".into()));
        }

        let name_at = |index_off: u32, i: usize| -> Result<String, AssetError> {
            let mut n = Cursor::new(data);
            n.seek(index_off as u64 + i as u64 * 6)?;
            cstr_at(data, n.u32()? as u64)
        };

        c.seek(category_off as u64)?;
        let mut categories = Vec::with_capacity(category_count);
        for i in 0..category_count {
            let instance_limit = c.u8()?;
            let fade_in_ms = c.u16()?;
            let fade_out_ms = c.u16()?;
            let max_instance_behavior = c.u8()? >> 3;
            let parent = c.u16()?;
            let volume_byte = c.u8()?;
            let visibility = c.u8()?;
            let volume_centibels = volbyte_to_centibels(volume_byte);
            categories.push(Category {
                name: name_at(category_name_index_off, i)?,
                instance_limit,
                fade_in_ms,
                fade_out_ms,
                max_instance_behavior,
                parent,
                volume_byte,
                volume_centibels,
                volume_amplitude: centibels_to_amplitude(volume_centibels),
                visibility,
            });
        }

        c.seek(variable_off as u64)?;
        let mut variables = Vec::with_capacity(variable_count);
        for i in 0..variable_count {
            variables.push(XactVariable {
                accessibility: c.u8()?,
                initial: c.f32()?,
                min: c.f32()?,
                max: c.f32()?,
                name: name_at(variable_name_index_off, i)?,
            });
        }

        let mut rpcs = Vec::with_capacity(rpc_count);
        if rpc_count > 0 {
            c.seek(rpc_off as u64)?;
        }
        for _ in 0..rpc_count {
            let code = c.pos() as u32;
            let variable = c.u16()?;
            let point_count = c.u8()? as usize;
            let parameter = c.u16()?;
            if variable as usize >= variables.len() {
                return Err(AssetError::Corrupt(format!("RPC variable {variable} out of range")));
            }
            let mut points = Vec::with_capacity(point_count);
            for _ in 0..point_count {
                let x = c.f32()?;
                let y = c.f32()?;
                let t = c.u8()?;
                let kind = RpcPointType::from_byte(t).ok_or_else(|| AssetError::Corrupt(format!("RPC point type {t}")))?;
                points.push(RpcPoint { x, y, kind });
            }
            rpcs.push(Rpc { code, variable, parameter, curve: RpcCurve { points } });
        }

        Ok(AudioEngineSettings { content_version, format_version, platform, categories, variables, rpcs, dsp_preset_count })
    }

    pub fn variable_index(&self, name: &str) -> Option<usize> {
        self.variables.iter().position(|v| v.name == name)
    }

    pub fn category_index(&self, name: &str) -> Option<usize> {
        self.categories.iter().position(|c| c.name == name)
    }

    /// The RPC whose file offset is `code` (a sound's RPC reference).
    pub fn rpc_by_code(&self, code: u32) -> Option<&Rpc> {
        self.rpcs.iter().find(|r| r.code == code)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A tiny settings file built by hand: 1 category, 2 variables (one cue-settable `Volume`), 1 volume RPC with two
    /// points. Offsets are computed as the XACT tool lays them out (header, then the blocks in the order below).
    pub(crate) fn tiny_xgs() -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(b"XGSF");
        v.extend_from_slice(&46u16.to_le_bytes());
        v.extend_from_slice(&42u16.to_le_bytes());
        v.extend_from_slice(&[0xaa, 0xbb]); // crc
        v.extend_from_slice(&[0; 8]); // modified
        v.push(3); // platform
        for n in [1u16, 2, 0, 0, 1, 0, 0] {
            v.extend_from_slice(&n.to_le_bytes());
        }
        let header_end = v.len() + 11 * 4;
        let cat_off = header_end;
        let var_off = cat_off + 10;
        let rpc_off = var_off + 26;
        let cat_idx = rpc_off + 2 + 1 + 2 + 2 * 9;
        let var_idx = cat_idx + 6;
        let cat_name = var_idx + 12;
        let var_names = cat_name + 6;
        for o in [cat_off, var_off, 0, cat_idx, 0, var_idx, cat_name, var_names, rpc_off, 0xffff_ffff, 0xffff_ffff] {
            v.extend_from_slice(&(o as u32).to_le_bytes());
        }
        assert_eq!(v.len(), header_end);
        // category: limit 255, fade 0/0, behaviour byte 0, parent 0xffff, volume byte 0xb4, visibility 1
        v.extend_from_slice(&[0xff, 0, 0, 0, 0, 0, 0xff, 0xff, 0xb4, 1]);
        // variable 0 "Distance" readonly+public, variable 1 "Volume" public+cue
        for (acc, init, min, max) in [(0x3u8, 0.0f32, 0.0f32, 1.0f32), (0x5u8, 1.0, 0.0, 1.0)] {
            v.push(acc);
            for f in [init, min, max] {
                v.extend_from_slice(&f.to_le_bytes());
            }
        }
        // rpc: variable 1, 2 points, parameter 0 (volume)
        v.extend_from_slice(&1u16.to_le_bytes());
        v.push(2);
        v.extend_from_slice(&0u16.to_le_bytes());
        for (x, y) in [(0.0f32, -2500.0f32), (1.0, 600.0)] {
            v.extend_from_slice(&x.to_le_bytes());
            v.extend_from_slice(&y.to_le_bytes());
            v.push(0);
        }
        // name indices
        v.extend_from_slice(&(cat_name as u32).to_le_bytes());
        v.extend_from_slice(&0xffffu16.to_le_bytes());
        v.extend_from_slice(&(var_names as u32).to_le_bytes());
        v.extend_from_slice(&0xffffu16.to_le_bytes());
        v.extend_from_slice(&((var_names + 9) as u32).to_le_bytes());
        v.extend_from_slice(&0xffffu16.to_le_bytes());
        v.extend_from_slice(b"Music\0");
        v.extend_from_slice(b"Distance\0");
        v.extend_from_slice(b"Volume\0");
        v
    }

    #[test]
    fn parses_a_hand_built_file() {
        let bytes = tiny_xgs();
        let s = AudioEngineSettings::parse(&bytes).unwrap();
        assert_eq!((s.content_version, s.format_version, s.platform), (46, 42, 3));
        assert_eq!(s.categories.len(), 1);
        assert_eq!(s.categories[0].name, "Music");
        assert_eq!((s.categories[0].instance_limit, s.categories[0].parent, s.categories[0].volume_byte), (255, 0xffff, 0xb4));
        assert_eq!(s.variables.len(), 2);
        assert_eq!(s.variables[1].name, "Volume");
        assert_eq!(s.variable_index("Distance"), Some(0));
        assert!(!s.variables[0].cue_settable() && s.variables[1].cue_settable());
        assert_eq!(s.rpcs.len(), 1);
        let r = &s.rpcs[0];
        assert_eq!((r.variable, r.parameter), (1, RPC_PARAMETER_VOLUME));
        assert_eq!(r.curve.points.len(), 2);
        assert_eq!(r.curve.eval(0.5), -950.0);
        assert!(s.rpc_by_code(r.code).is_some());
    }

    #[test]
    fn bad_input_is_an_error_not_a_panic() {
        let good = tiny_xgs();
        assert!(matches!(AudioEngineSettings::parse(b"XGS"), Err(AssetError::Truncated)));
        let mut v = good.clone();
        v[0] = b'Y';
        assert!(matches!(AudioEngineSettings::parse(&v), Err(AssetError::Corrupt(_))));
        let mut v = good.clone();
        v[4] = 7;
        assert!(matches!(AudioEngineSettings::parse(&v), Err(AssetError::Unsupported(_))));
        for cut in 0..good.len() {
            // Never panics; a cut file is an error (or, for cuts inside the trailing names, still an error).
            assert!(AudioEngineSettings::parse(&good[..cut]).is_err(), "cut {cut}");
        }
        // An RPC naming a missing variable.
        let mut v = good.clone();
        let rpc = AudioEngineSettings::parse(&good).unwrap().rpcs[0].code as usize;
        v[rpc] = 9;
        assert!(matches!(AudioEngineSettings::parse(&v), Err(AssetError::Corrupt(_))));
    }

    /// The game's real 489-byte file (skipped when the install is absent).
    #[test]
    fn real_settings_file() {
        let Ok(root) = crate::AssetRoot::find() else {
            eprintln!("skipped: no Content/ found");
            return;
        };
        let path = root.content_dir().join("TerrariaMusic.xgs");
        let Ok(bytes) = std::fs::read(&path) else {
            eprintln!("skipped: no TerrariaMusic.xgs");
            return;
        };
        assert_eq!(bytes.len(), 489);
        let s = AudioEngineSettings::parse(&bytes).unwrap();
        assert_eq!((s.content_version, s.format_version, s.platform), (46, 42, 3));
        let names: Vec<&str> = s.categories.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Global", "Default", "Music"]);
        let vars: Vec<&str> = s.variables.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(
            vars,
            ["NumCueInstances", "AttackTime", "ReleaseTime", "OrientationAngle", "DopplerPitchScalar", "SpeedOfSound", "Distance", "Volume"]
        );
        assert_eq!(s.dsp_preset_count, 0);
        // Every category: instance limit 255, no fades, behaviour fail, volume byte 180 (a value FAudio does not apply
        // unless the host sets a category volume). Global has no parent; Default and Music hang off Global.
        for (i, c) in s.categories.iter().enumerate() {
            assert_eq!((c.instance_limit, c.fade_in_ms, c.fade_out_ms, c.max_instance_behavior, c.volume_byte), (255, 0, 0, 0, 180));
            assert_eq!(c.parent, if i == 0 { 0xffff } else { 0 });
        }
        // Volume: public + per cue, 0..1, initial 0. NumCueInstances, AttackTime and ReleaseTime are not settable by
        // the host.
        assert_eq!(s.variables[7].initial, 0.0);
        assert!(!s.variables[0].cue_settable());
        // The Volume RPC: a two-point linear curve from -25 dB at 0 to +6 dB at 1.
        assert_eq!(s.rpcs.len(), 1);
        let r = &s.rpcs[0];
        assert_eq!((s.variables[r.variable as usize].name.as_str(), r.parameter), ("Volume", RPC_PARAMETER_VOLUME));
        assert_eq!(
            r.curve.points,
            vec![
                RpcPoint { x: 0.0, y: -2500.0, kind: RpcPointType::Linear },
                RpcPoint { x: 1.0, y: 600.0, kind: RpcPointType::Linear }
            ]
        );
        let vol = &s.variables[s.variable_index("Volume").unwrap()];
        assert!(vol.cue_settable());
        assert_eq!((vol.min, vol.max), (0.0, 1.0));
    }
}
