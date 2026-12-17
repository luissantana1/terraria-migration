//! XACT's volume math (plan 70, 8h1b, decision g2), as FAudio's FACT layer (`FACT_internal.c`) evaluates it. Pure
//! functions and small value types; the file readers that fill them are in `trs_assets::xact` (`xsb.rs`, `xgs.rs`).
//!
//! Sources (read as reference only, written here in our own words): FAudio (zlib licence) `src/FACT_internal.c`
//! `read_volbyte`, `FACT_INTERNAL_CalculateAmplitudeRatio`, `FACT_INTERNAL_CalculateRPC`, `FACT_INTERNAL_UpdateRPCs`,
//! `FACT_INTERNAL_UpdateSound`; `src/FACT.c` `FACTCue_SetVariable`, `FACTWave_SetVolume`, `FACTAudioEngine_SetVolume`.
//!
//! **The law for a music cue.** Every `Music_N` cue is a simple cue over one sound with a single `Volume` RPC. While the
//! cue plays, FACT sets the wave voice's volume to
//!
//! ```text
//! amplitude(sound.volume + track.volume + rpcVolume + eventVolume) * category.currentVolume * fade
//! amplitude(cB) = 10 ^ (cB / 2000)          cB in hundredths of a decibel
//! sound.volume  = 3969 * log10(byte / 28240) + 8715     (the XSB volume byte, "read_volbyte")
//! rpcVolume     = the RPC curve evaluated at the cue's Volume variable (in cB)
//! ```
//!
//! and FAudio clamps the result to `0..=16777216` (`FACTVOLUME_MIN`, `FACTVOLUME_MAX`). For the game's bank the sound
//! byte is 90 (-11.94 dB) and the curve runs from -2500 cB at `Volume` 0 to +600 cB at 1 (linear in dB), so a cue at
//! `Volume = 1` plays at about 0.504 (-5.9 dB) and one at `Volume = 0` at about 0.014 (-36.9 dB), not silence (see
//! `cue_volume_law_game_values`).
//! The category's volume byte is NOT applied: FAudio starts `currentVolume` at 1.0 and only
//! `FACTAudioEngine_SetVolume` changes it, which the game never calls.

/// `ACCESSIBILITY_PUBLIC` (FACT_internal.h): the host may set or read the variable.
pub const ACCESSIBILITY_PUBLIC: u8 = 0x1;
/// `ACCESSIBILITY_READONLY`.
pub const ACCESSIBILITY_READONLY: u8 = 0x2;
/// `ACCESSIBILITY_CUE`: a per-cue variable (otherwise global).
pub const ACCESSIBILITY_CUE: u8 = 0x4;

/// FAudio's `FACTVOLUME_MAX`.
pub const FACT_VOLUME_MAX: f32 = 16_777_216.0;

/// `read_volbyte`: the XSB and XGS volume byte as hundredths of a decibel (`3969 * log10(b / 28240) + 8715`; the
/// formula is XACT's, measured by FNA's author). Byte 0 is minus infinity.
pub fn volbyte_to_centibels(b: u8) -> f32 {
    (3969.0 * (b as f64 / 28240.0).log10() + 8715.0) as f32
}

/// `FACT_INTERNAL_CalculateAmplitudeRatio`: `10 ^ (cB / 2000)` in double precision, returned as `f32`.
pub fn centibels_to_amplitude(cb: f32) -> f32 {
    10.0f64.powf(cb as f64 / 2000.0) as f32
}

/// The shape of the curve between a point and the next (`enum rpc_point_type`; the type of the left point counts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RpcPointType {
    Linear,
    Fast,
    Slow,
    SinCos,
}

impl RpcPointType {
    /// The stored byte; an unknown value is `None` (FAudio asserts).
    pub fn from_byte(b: u8) -> Option<RpcPointType> {
        match b {
            0 => Some(RpcPointType::Linear),
            1 => Some(RpcPointType::Fast),
            2 => Some(RpcPointType::Slow),
            3 => Some(RpcPointType::SinCos),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RpcPoint {
    pub x: f32,
    pub y: f32,
    pub kind: RpcPointType,
}

/// A runtime parameter control curve (`FACTRPC` points).
#[derive(Clone, Debug, PartialEq)]
pub struct RpcCurve {
    pub points: Vec<RpcPoint>,
}

impl RpcCurve {
    /// `FACT_INTERNAL_CalculateRPC`: flat before the first and after the last point; between two points the left
    /// point's type shapes the interpolation (all in `f32`, `powf` and `sqrt` as the C code). An empty curve is 0.
    pub fn eval(&self, var: f32) -> f32 {
        let p = &self.points;
        let (Some(first), Some(last)) = (p.first(), p.last()) else { return 0.0 };
        if var <= first.x {
            return first.y;
        }
        if var >= last.x {
            return last.y;
        }
        let mut result = 0.0f32;
        for i in 0..p.len() - 1 {
            result = p[i].y;
            if var >= p[i].x && var <= p[i + 1].x {
                let max_x = p[i + 1].x - p[i].x;
                let max_y = p[i + 1].y - p[i].y;
                let dxn = (var - p[i].x) / max_x;
                match p[i].kind {
                    RpcPointType::Linear => result += max_y * dxn,
                    RpcPointType::Fast => result += max_y * (1.0 - (1.0 - dxn.powf(1.0 / 1.5)).powf(1.5)),
                    RpcPointType::Slow => result += max_y * (1.0 - (1.0 - dxn.powf(1.5)).powf(1.0 / 1.5)),
                    RpcPointType::SinCos => {
                        if max_y > 0.0 {
                            result += max_y * (1.0 - (1.0 - dxn.sqrt()).powf(2.0));
                        } else {
                            result += max_y * (1.0 - (1.0 - dxn.powf(2.0)).sqrt());
                        }
                    }
                }
                break;
            }
        }
        result
    }
}

/// One variable of the engine settings (`FACTVariable` and its name).
#[derive(Clone, Debug, PartialEq)]
pub struct XactVariable {
    pub name: String,
    pub accessibility: u8,
    pub initial: f32,
    pub min: f32,
    pub max: f32,
}

impl XactVariable {
    /// `FACTCue_SetVariable` accepts the variable: public, per cue and not read-only. Otherwise it returns an error code
    /// that FNA's `Cue.SetVariable` ignores.
    pub fn cue_settable(&self) -> bool {
        self.accessibility & ACCESSIBILITY_PUBLIC != 0
            && self.accessibility & ACCESSIBILITY_CUE != 0
            && self.accessibility & ACCESSIBILITY_READONLY == 0
    }
}

/// What the cue's variables do to its voice volume: the variable list (for `Cue.SetVariable` by name), the cue's base
/// volume and the `Volume` RPC curve.
#[derive(Clone, Debug, PartialEq)]
pub struct CueVolumeLaw {
    pub variables: Vec<XactVariable>,
    /// Index into `variables` of the variable the volume RPC reads (`Volume`).
    pub volume_variable: usize,
    /// `sound.volume + track.volume` in cB (a simple cue: the sound's volume byte, no track volume).
    pub base_centibels: f32,
    /// The volume RPC of the sound; `None`: the variable does not change the volume.
    pub curve: Option<RpcCurve>,
}

/// What `Cue.SetVariable(name, v)` does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SetVariable {
    /// No such variable: FNA throws `IndexOutOfRangeException`.
    Unknown,
    /// The variable exists but the host may not set it: FACT returns an error code and FNA ignores it.
    Ignored,
    /// The variable was set (clamped to its range); the cue's volume is now `gain`.
    Set { value: f32, gain: f32 },
}

impl CueVolumeLaw {
    pub fn variable_index(&self, name: &str) -> Option<usize> {
        self.variables.iter().position(|v| v.name == name)
    }

    /// The cue's voice volume for a value of the volume variable: the clamp of `FACTCue_SetVariable` (to the variable's
    /// range), the RPC, the amplitude conversion and the `FACTWave_SetVolume` clamp. The category and fade factors
    /// are 1.0 for the game (see the module text).
    pub fn gain_for(&self, variable_value: f32) -> f32 {
        let var = self.variables.get(self.volume_variable);
        let v = match var {
            Some(var) if var.min <= var.max => variable_value.clamp(var.min, var.max),
            _ => variable_value,
        };
        let rpc = self.curve.as_ref().map_or(0.0, |c| c.eval(v));
        let amp = centibels_to_amplitude(self.base_centibels + rpc);
        if amp.is_nan() {
            0.0
        } else {
            amp.clamp(0.0, FACT_VOLUME_MAX)
        }
    }

    /// The gain of a freshly prepared cue: the variable at its initial value (`FACTSoundBank_Prepare`).
    pub fn initial_gain(&self) -> f32 {
        self.gain_for(self.variables.get(self.volume_variable).map_or(0.0, |v| v.initial))
    }

    /// `Cue.SetVariable(name, value)` as FNA and FACT process it.
    pub fn set_variable(&self, name: &str, value: f32) -> SetVariable {
        let Some(i) = self.variable_index(name) else { return SetVariable::Unknown };
        let var = &self.variables[i];
        if !var.cue_settable() {
            return SetVariable::Ignored;
        }
        let value = if var.min <= var.max { value.clamp(var.min, var.max) } else { value };
        let gain = if i == self.volume_variable { self.gain_for(value) } else { f32::NAN };
        SetVariable::Set { value, gain }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game_law() -> CueVolumeLaw {
        CueVolumeLaw {
            variables: vec![XactVariable { name: "Volume".into(), accessibility: 0x5, initial: 1.0, min: 0.0, max: 1.0 }],
            volume_variable: 0,
            base_centibels: volbyte_to_centibels(90),
            curve: Some(RpcCurve {
                points: vec![
                    RpcPoint { x: 0.0, y: -2500.0, kind: RpcPointType::Linear },
                    RpcPoint { x: 1.0, y: 600.0, kind: RpcPointType::Linear },
                ],
            }),
        }
    }

    #[test]
    fn volbyte_formula() {
        // 3969 * log10(90 / 28240) + 8715 = -1194.09
        let cb = volbyte_to_centibels(90);
        assert!((cb + 1194.09).abs() < 0.05, "{cb}");
        // The loudest byte: 3969 * log10(255 / 28240) + 8715 = 601.1 cB, XACT's +6 dB ceiling.
        assert!((volbyte_to_centibels(255) - 601.08).abs() < 0.05);
        assert_eq!(volbyte_to_centibels(0), f32::NEG_INFINITY);
        assert_eq!(centibels_to_amplitude(f32::NEG_INFINITY), 0.0);
    }

    #[test]
    fn amplitude_is_ten_to_cb_over_2000() {
        assert_eq!(centibels_to_amplitude(0.0), 1.0);
        assert!((centibels_to_amplitude(-2000.0) - 0.1).abs() < 1e-7);
        assert!((centibels_to_amplitude(2000.0) - 10.0).abs() < 1e-5);
        assert!((centibels_to_amplitude(-600.0) - 0.501_187).abs() < 1e-6, "-6 dB");
    }

    #[test]
    fn rpc_curve_types() {
        let mk = |kind| RpcCurve {
            points: vec![
                RpcPoint { x: 0.0, y: 0.0, kind },
                RpcPoint { x: 1.0, y: 100.0, kind: RpcPointType::Linear },
            ],
        };
        // End points and flat extensions.
        for k in [RpcPointType::Linear, RpcPointType::Fast, RpcPointType::Slow, RpcPointType::SinCos] {
            let c = mk(k);
            assert_eq!(c.eval(-5.0), 0.0);
            assert_eq!(c.eval(0.0), 0.0);
            assert_eq!(c.eval(1.0), 100.0);
            assert_eq!(c.eval(9.0), 100.0);
        }
        assert_eq!(mk(RpcPointType::Linear).eval(0.25), 25.0);
        // Hand values: fast at 0.5 = 1 - (1 - 0.5^(1/1.5))^1.5; slow at 0.5 = 1 - (1 - 0.5^1.5)^(1/1.5); sincos rising
        // at 0.25 = 1 - (1 - 0.5)^2 = 0.75.
        let fast = 100.0 * (1.0 - (1.0 - 0.5f64.powf(1.0 / 1.5)).powf(1.5));
        let slow = 100.0 * (1.0 - (1.0 - 0.5f64.powf(1.5)).powf(1.0 / 1.5));
        assert!((mk(RpcPointType::Fast).eval(0.5) as f64 - fast).abs() < 1e-3);
        assert!((mk(RpcPointType::Slow).eval(0.5) as f64 - slow).abs() < 1e-3);
        assert!((mk(RpcPointType::SinCos).eval(0.25) - 75.0).abs() < 1e-3);
        // A falling sincos uses the other branch: y goes 100 -> 0, at 0.6: 100 + -100 * (1 - sqrt(1 - 0.36)) = 100 - 20.
        let falling = RpcCurve {
            points: vec![
                RpcPoint { x: 0.0, y: 100.0, kind: RpcPointType::SinCos },
                RpcPoint { x: 1.0, y: 0.0, kind: RpcPointType::Linear },
            ],
        };
        assert!((falling.eval(0.6) - 80.0).abs() < 1e-3);
        // Three points: the left point of the segment decides the type.
        let three = RpcCurve {
            points: vec![
                RpcPoint { x: 0.0, y: 0.0, kind: RpcPointType::Linear },
                RpcPoint { x: 1.0, y: 10.0, kind: RpcPointType::Linear },
                RpcPoint { x: 2.0, y: 30.0, kind: RpcPointType::Linear },
            ],
        };
        assert_eq!(three.eval(1.5), 20.0);
        assert_eq!(RpcCurve { points: vec![] }.eval(0.3), 0.0);
    }

    #[test]
    fn cue_volume_law_game_values() {
        let law = game_law();
        // Volume 1: -11.94 dB + 6 dB = -5.94 dB.
        let g1 = law.gain_for(1.0);
        let want1 = 10f64.powf((volbyte_to_centibels(90) as f64 + 600.0) / 2000.0);
        assert!((g1 as f64 - want1).abs() < 1e-6 && (g1 - 0.504).abs() < 0.002, "{g1}");
        // Volume 0: -11.94 dB - 25 dB = -36.94 dB.
        let g0 = law.gain_for(0.0);
        assert!((g0 - 0.01418).abs() < 0.0005, "{g0}");
        // Volume 0.5: the curve is linear in dB: -1250 cB.
        let gh = law.gain_for(0.5);
        let wanth = 10f64.powf((volbyte_to_centibels(90) as f64 - 950.0) / 2000.0);
        assert!((gh as f64 - wanth).abs() < 1e-6);
        // Out of range values clamp to the variable's range first.
        assert_eq!(law.gain_for(7.0), g1);
        assert_eq!(law.gain_for(-3.0), g0);
        assert_eq!(law.initial_gain(), g1);
    }

    #[test]
    fn set_variable_outcomes() {
        let mut law = game_law();
        law.variables.push(XactVariable { name: "Distance".into(), accessibility: 0x6, initial: 0.0, min: 0.0, max: 1.0 });
        assert_eq!(law.set_variable("Nope", 1.0), SetVariable::Unknown);
        assert_eq!(law.set_variable("Distance", 1.0), SetVariable::Ignored, "read-only: FNA ignores the error code");
        match law.set_variable("Volume", 2.0) {
            SetVariable::Set { value, gain } => {
                assert_eq!(value, 1.0);
                assert_eq!(gain, law.gain_for(1.0));
            }
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn no_curve_means_the_variable_does_not_change_the_volume() {
        let mut law = game_law();
        law.curve = None;
        assert_eq!(law.gain_for(0.0), law.gain_for(1.0));
        law.base_centibels = f32::NEG_INFINITY;
        assert_eq!(law.gain_for(1.0), 0.0);
    }
}
