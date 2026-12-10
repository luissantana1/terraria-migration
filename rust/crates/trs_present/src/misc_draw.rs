//! Plan 69, 7g4 s2: the inputs of one `MiscShaderData` draw, the block of constant registers of its pass, and the CPU run of the
//! pass (the reference the device check, `trs_render_vk/tests/misc_gpu.rs`, compares with).
//!
//! `MiscShaderData.Apply` (pristine `Terraria/Graphics/Shaders/MiscShaderData.cs`) sets a fixed uniform set: `uColor`,
//! `uSecondaryColor`, `uSaturation`, `uOpacity`, `uShaderSpecificData`, `uTime` (`Main.GlobalTimeWrappedHourly`: the snapshot
//! clock, not a new one), then, for a draw with a `DrawData`, `uSourceRect`, `uDrawPosition` and `uImageSize0` (the texture's size), or
//! `uSourceRect` (0, 0, 4, 4) with none; `UseImage0/1/2` give `uImageSize0/1/2` the image size; `UseProjectionMatrix` or
//! `UseSpriteTransformMatrix` give `MatrixTransform`. [`MiscParams`] holds those values; [`misc_registers`] runs the pass's preshader
//! (the same evaluator as the dye passes: [`crate::dye_draw::dye_block`], the pass records are `DyePass`) and returns c0-c15.
//!
//! Defaults, as the `MiscShaderData` fields: `uColor` and `uSecondaryColor` (1, 1, 1), `uSaturation` 1, `uOpacity` 1,
//! `uShaderSpecificData` zero.
//!
//! `uImageSize2` is set by `Apply` but no pass reads it (the 14 parameters of `tools/pixel-shader-preshaders-status.json` do not
//! include it), so [`MiscParams`] does not carry it.

use crate::dye_draw::{dye_block, DyeDraw};
use crate::dye_program::DyePass;
use crate::misc_program::{MISC_PASSES, MISC_VERTEX_STAGE};
use crate::shader_ref::{target_byte, PsProgram, Tex2D};

/// The misc pass of a vanilla pass name (`MagicMissile`, `HorizonClouds`, ...): its index in [`MISC_PASSES`] (the index of
/// `trs_render::ShaderId::misc`).
pub fn misc_pass_index(name: &str) -> Option<usize> {
    MISC_PASSES.iter().position(|p| p.name == name)
}

/// The values one `MiscShaderData.Apply` writes (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MiscParams {
    pub color: [f32; 3],
    pub secondary_color: [f32; 3],
    pub saturation: f32,
    pub opacity: f32,
    pub shader_specific_data: [f32; 4],
    /// `Main.GlobalTimeWrappedHourly`, from the snapshot (the clock the dye passes read).
    pub time: f32,
    /// `uSourceRect`: the draw's source rectangle (x, y, w, h), zero for a draw whose `DrawData` has none, (0, 0, 4, 4) when
    /// `Apply` gets no `DrawData` at all.
    pub source_rect: [f32; 4],
    /// `uDrawPosition`: the `DrawData` position (kept from the last draw that had one when `Apply` gets none).
    pub draw_position: [f32; 2],
    /// `uImageSize0` and `uImageSize1`: the size of the bound texture 0 (the draw's own, or `UseImage0`) and of `UseImage1`.
    pub image_size0: [f32; 2],
    pub image_size1: [f32; 2],
}

impl Default for MiscParams {
    fn default() -> Self {
        Self {
            color: [1.0; 3],
            secondary_color: [1.0; 3],
            saturation: 1.0,
            opacity: 1.0,
            shader_specific_data: [0.0; 4],
            time: 0.0,
            source_rect: [0.0; 4],
            draw_position: [0.0; 2],
            image_size0: [0.0; 2],
            image_size1: [0.0; 2],
        }
    }
}

impl MiscParams {
    /// The parameters as the dye evaluator's draw (every parameter the passes read by name; the rest stay zero).
    pub fn draw(&self) -> DyeDraw {
        let mut d = DyeDraw::default();
        let set = |d: &mut DyeDraw, n: &str, v: [f32; 4]| d.set(n, v).expect("a known parameter");
        set(&mut d, "uColor", [self.color[0], self.color[1], self.color[2], 0.0]);
        set(&mut d, "uSecondaryColor", [self.secondary_color[0], self.secondary_color[1], self.secondary_color[2], 0.0]);
        set(&mut d, "uSaturation", [self.saturation, 0.0, 0.0, 0.0]);
        set(&mut d, "uOpacity", [self.opacity, 0.0, 0.0, 0.0]);
        set(&mut d, "uShaderSpecificData", self.shader_specific_data);
        set(&mut d, "uTime", [self.time, 0.0, 0.0, 0.0]);
        set(&mut d, "uSourceRect", self.source_rect);
        set(&mut d, "uDrawPosition", [self.draw_position[0], self.draw_position[1], 0.0, 0.0]);
        set(&mut d, "uImageSize0", [self.image_size0[0], self.image_size0[1], 0.0, 0.0]);
        set(&mut d, "uImageSize1", [self.image_size1[0], self.image_size1[1], 0.0, 0.0]);
        d
    }
}

/// c0-c15 of misc pass `pass` (an index of [`MISC_PASSES`]) for one draw: the CTAB-named registers are the parameters, the
/// preshader's outputs the others. `Err` for an index out of range or a preshader that cannot run.
pub fn misc_registers(pass: usize, params: &MiscParams) -> Result<[[f32; 4]; 16], String> {
    let p = MISC_PASSES.get(pass).ok_or_else(|| format!("misc pass {pass} out of range"))?;
    dye_block(p, &params.draw())
}

/// `MatrixTransform` as the vertex stage reads it: XNA's `Matrix` (rows `m[row][col]`, the row-vector convention
/// `v * M`) as D3D's `c16..c19`, the columns (`D3DXPC_MATRIX_COLUMNS`), so `oPos.x = dot(v, columns[0])`.
pub fn matrix_columns(m: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    [0, 1, 2, 3].map(|c| [m[0][c], m[1][c], m[2][c], m[3][c]])
}

/// The vertex stage of a pass: 0 the sprite stage (the pass has no vertex shader of its own), 1 the strip stage (texcoord
/// Vector3), 2 the sprite-vertex stage with its own matrix (texcoord Vector2, t1 = the position).
pub fn vertex_stage(pass: usize) -> u8 {
    MISC_VERTEX_STAGE[pass]
}

fn program(pass: &DyePass, registers: &[[f32; 4]; 16]) -> Result<PsProgram, String> {
    crate::dye_draw::program(pass, registers)
}

/// The pass on the CPU for one pixel: `v0 = colour`, `t0` and `t1` the interpolated texcoord and position, and the three samplers
/// (s0 the draw's texture or `UseImage0`, s1, s2). The output is written to an 8-bit target; returns its bytes.
pub fn run_misc(pass: usize, registers: &[[f32; 4]; 16], colour: [f32; 4], t0: [f32; 3], t1: [f32; 2], samplers: [&dyn Tex2D; 3]) -> Result<[u8; 4], String> {
    let p = MISC_PASSES.get(pass).ok_or_else(|| format!("misc pass {pass} out of range"))?;
    let prog = program(p, registers)?;
    let out = prog.run_t(colour, &[[t0[0], t0[1], t0[2], 0.0], [t1[0], t1[1], 0.0, 0.0]], &samplers)?;
    Ok(out.map(target_byte))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::misc_program::{MISC_READS_T1, MISC_SAMPLER_MASK};

    struct Flat([f32; 4]);
    impl Tex2D for Flat {
        fn sample(&self, _u: f32, _v: f32) -> [f32; 4] {
            self.0
        }
    }

    fn sample_params() -> MiscParams {
        MiscParams {
            color: [0.2, 0.6, 0.9],
            secondary_color: [0.9, 0.1, 0.4],
            saturation: 0.5,
            opacity: 0.8,
            shader_specific_data: [120.0, 80.0, 0.5, 3.0],
            time: 12.5,
            source_rect: [10.0, 4.0, 16.0, 8.0],
            draw_position: [30.0, 40.0],
            image_size0: [64.0, 32.0],
            image_size1: [48.0, 24.0],
        }
    }

    #[test]
    fn the_sixteen_passes_are_the_names_of_the_registrations() {
        let names: Vec<&str> = MISC_PASSES.iter().map(|p| p.name).collect();
        assert_eq!(names.len(), 16);
        // trs_render's MISC_PASS_NAMES is "misc_" + these, in this order.
        for (i, n) in trs_render::shaders::MISC_PASS_NAMES.iter().enumerate() {
            assert_eq!(*n, format!("misc_{}", names[i]), "misc id {i}");
        }
        assert_eq!(misc_pass_index("MagicMissile"), Some(7));
        assert_eq!(misc_pass_index("WaterDebugDraw"), None, "a ScreenShader pass (7g5)");
    }

    #[test]
    fn pass_indices_are_the_technique_indices() {
        // The 7g4 s1 binding: HorizonClouds is pass 58 (not 62, which is LensFlare), MagicMissile 53, MouseItem 63.
        let idx = |n: &str| MISC_PASSES[misc_pass_index(n).unwrap()].pass_index;
        assert_eq!((idx("HorizonClouds"), idx("LensFlare"), idx("MagicMissile"), idx("MouseItem"), idx("Aurora")), (58, 62, 53, 63, 60));
    }

    #[test]
    fn every_pass_has_registers_that_run() {
        for (i, p) in MISC_PASSES.iter().enumerate() {
            let r = misc_registers(i, &sample_params()).unwrap_or_else(|e| panic!("{e}"));
            assert!(r.iter().flatten().all(|v| v.is_finite()), "{} has a non-finite constant", p.name);
            let (a, b, c) = (Flat([0.5, 0.25, 0.75, 1.0]), Flat([0.3, 0.6, 0.9, 0.8]), Flat([0.1, 0.2, 0.3, 0.4]));
            let out = run_misc(i, &r, [1.0, 0.5, 0.25, 1.0], [0.3, 0.7, 0.0], [20.0, 30.0], [&a, &b, &c]).unwrap_or_else(|e| panic!("{}: {e}", p.name));
            let _ = out;
            // The declared sampler and t1 use match the body.
            assert_eq!(MISC_READS_T1[i], p.body.contains("t1"), "{}", p.name);
            let mask = (0..3).fold(0u8, |m, s| if p.body.contains(&format!("dcl_2d s{s}")) { m | (1 << s) } else { m });
            assert_eq!(MISC_SAMPLER_MASK[i], mask, "{}", p.name);
        }
    }

    #[test]
    fn lens_flare_is_texel_times_colour_times_the_visibility_alpha() {
        // Pass 62 (LensFlare): out = texel(s0, t0) * v0 * alpha(s1 at (0.5, 0.5)); no constants. This is the body that the 7g1
        // stand-in `horizon_clouds` ports (it was filed under the wrong name).
        let i = misc_pass_index("LensFlare").unwrap();
        let r = misc_registers(i, &MiscParams::default()).unwrap();
        let (s0, s1) = (Flat([0.5, 0.25, 0.75, 1.0]), Flat([0.0, 0.0, 0.0, 0.5]));
        let out = run_misc(i, &r, [1.0, 0.5, 0.25, 0.5], [0.3, 0.7, 0.0], [0.0; 2], [&s0, &s1, &s1]).unwrap();
        let want = crate::shader_ref::horizon_clouds_port([0.5, 0.25, 0.75, 1.0], [1.0, 0.5, 0.25, 0.5], 0.5).map(target_byte);
        assert_eq!(out, want);
    }

    #[test]
    fn a_parameter_reaches_the_registers_that_read_it() {
        // Negative control: a moved uShaderSpecificData changes a pass that reads it (HorizonClouds' c2 is its z, the visibility).
        let i = misc_pass_index("HorizonClouds").unwrap();
        let a = misc_registers(i, &sample_params()).unwrap();
        let mut moved = sample_params();
        moved.shader_specific_data[2] = 0.9;
        let b = misc_registers(i, &moved).unwrap();
        assert_ne!(a, b);
        // MouseItem reads uColor and uSaturation straight from parameters (c0 and c1 by the CTAB).
        let m = misc_pass_index("MouseItem").unwrap();
        let r = misc_registers(m, &sample_params()).unwrap();
        assert_eq!(&r[0][..3], &[0.2, 0.6, 0.9]);
        assert_eq!(r[1][0], 0.5);
    }

    #[test]
    fn the_matrix_is_given_as_columns() {
        let m = [[1.0, 2.0, 3.0, 4.0], [5.0, 6.0, 7.0, 8.0], [9.0, 10.0, 11.0, 12.0], [13.0, 14.0, 15.0, 16.0]];
        let c = matrix_columns(m);
        assert_eq!(c[0], [1.0, 5.0, 9.0, 13.0]);
        // v * M: x' = v.x*M11 + v.y*M21 + v.z*M31 + v.w*M41 = dot(v, column 0).
        let v = [2.0f32, 3.0, 0.0, 1.0];
        let x: f32 = (0..4).map(|k| v[k] * m[k][0]).sum();
        let d: f32 = (0..4).map(|k| v[k] * c[0][k]).sum();
        assert_eq!(x, d);
    }

    #[test]
    fn vertex_passes_are_the_six() {
        let vs: Vec<&str> = MISC_PASSES.iter().enumerate().filter(|(i, _)| vertex_stage(*i) != 0).map(|(_, p)| p.name).collect();
        assert_eq!(vs, ["Aurora", "FinalFractalVertex", "HorizonClouds", "LitNature", "MagicMissile", "StormLightning"]);
    }
}
