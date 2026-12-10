//! Plan 69, 7g3 c: the inputs of one armour dye draw and the CPU run of its pass, the reference the device check compares
//! with (`trs_render_vk/tests/dye_gpu.rs`).
//!
//! A draw sets the 14 parameters vanilla's `ArmorShaderData.Apply` and `MiscShaderData` name (`PARAM_NAMES`, each a
//! float4; the scalars use component 0). [`dye_block`] runs the pass's preshader in f64 and stores the 16 constant
//! registers the bodies read (the CTAB-named ones are the parameters themselves) as f32: the block the sprite carries
//! to the GPU (`blocks[base + N]` in the pass's shader). [`run_dye`] runs the body on the CPU with those constants.

use crate::dye_program::{DyePass, DYE_PASSES, MAX_DYE_REGISTER};
use crate::dye_preshader;
use crate::shader_ref::{target_byte, PsProgram, Tex2D};

/// The effect parameters the dye passes read, in the generator's order (`tools/gen-dye-glsl.py` `PARAMS`).
pub const PARAM_NAMES: [&str; 14] = [
    "uColor",
    "uDirection",
    "uDrawPosition",
    "uImageSize0",
    "uImageSize1",
    "uLightSource",
    "uOpacity",
    "uRotation",
    "uSaturation",
    "uSecondaryColor",
    "uShaderSpecificData",
    "uSourceRect",
    "uTargetPosition",
    "uTime",
];

/// The constant registers of one dye draw: 16 float4s (`MAX_DYE_REGISTER` is the largest the 40 passes use).
pub type DyeBlock = [[f32; 4]; 16];

/// The parameter values of one draw, by [`PARAM_NAMES`] index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DyeDraw {
    pub values: [[f32; 4]; 14],
}

impl Default for DyeDraw {
    fn default() -> Self {
        Self { values: [[0.0; 4]; 14] }
    }
}

impl DyeDraw {
    /// Sets a parameter by its effect name. Unknown names are an error.
    pub fn set(&mut self, name: &str, value: [f32; 4]) -> Result<(), String> {
        let i = PARAM_NAMES.iter().position(|n| *n == name).ok_or_else(|| format!("unknown dye parameter {name}"))?;
        self.values[i] = value;
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<[f32; 4], String> {
        let i = PARAM_NAMES.iter().position(|n| *n == name).ok_or_else(|| format!("unknown dye parameter {name}"))?;
        Ok(self.values[i])
    }
}

/// The dye pass of a name (`ArmorAcid`, ...), if the 40 passes have it.
pub fn dye_pass(name: &str) -> Option<&'static DyePass> {
    DYE_PASSES.iter().find(|p| p.name == name)
}

/// The block of a pass for one draw: the CTAB-named registers are the parameters; the preshader's outputs are computed
/// in f64 from the parameters and stored as f32. A register the body defines itself (`def`) is never written here.
pub fn dye_block(pass: &DyePass, draw: &DyeDraw) -> Result<DyeBlock, String> {
    dye_block_with(pass, &|name| draw.get(name))
}

/// `dye_block` with the parameters given by a lookup (7g5 s2: the ScreenShader parameters, which are not the dye set).
pub fn dye_block_with(pass: &DyePass, get: &dyn Fn(&str) -> Result<[f32; 4], String>) -> Result<DyeBlock, String> {
    let mut block = [[0f32; 4]; 16];
    for &(reg, name) in pass.uniforms {
        if reg as usize >= block.len() {
            return Err(format!("{}: uniform c{reg} beyond the block", pass.name));
        }
        block[reg as usize] = get(name)?;
    }
    let param = |name: &str, comp: usize| -> Result<f64, String> { Ok(get(name)?[comp] as f64) };
    let outputs = dye_preshader::run(pass.pre_inputs, pass.pre_literals, pass.pre_ins, &param)
        .map_err(|e| format!("{}: preshader: {e}", pass.name))?;
    for (reg, comp, v) in outputs {
        if reg as usize >= block.len() {
            return Err(format!("{}: preshader writes c{reg} beyond the block", pass.name));
        }
        block[reg as usize][comp as usize] = v as f32;
    }
    Ok(block)
}

/// The body of a pass as a CPU program, with the block's constants loaded into the registers the body does not define.
pub fn program(pass: &DyePass, block: &DyeBlock) -> Result<PsProgram, String> {
    let mut prog = PsProgram::from_lines(pass.body.lines()).map_err(|e| format!("{}: {e}", pass.name))?;
    for (r, value) in block.iter().enumerate() {
        if !prog.has_const(r) {
            prog.set_const(r, *value);
        }
    }
    Ok(prog)
}

/// The pass on the CPU for one texel and one colour: the body with `v0 = colour` and the two samplers (s0 the texture,
/// s1 the image of `UseImage` passes), the output written to an 8-bit target. Returns the target's bytes.
pub fn run_dye(pass: &DyePass, block: &DyeBlock, colour: [f32; 4], uv: [f32; 2], s0: &dyn Tex2D, s1: &dyn Tex2D) -> Result<[u8; 4], String> {
    let prog = program(pass, block)?;
    let out = prog.run(colour, uv, &[s0, s1])?;
    Ok(out.map(target_byte))
}

/// Sampler 1 on the CPU (plan 69, 7g3 e): a dye image as the device samples it, nearest with repeat addressing (the
/// renderer's dye sampler). A coordinate is wrapped into [0, 1) (`c - floor(c)`) and its texel is `floor(c * size)`, clamped
/// to the last texel. `rgba` is premultiplied RGBA8 from the top, as the renderer holds the image.
pub struct ImageTex<'a> {
    pub width: usize,
    pub height: usize,
    pub rgba: &'a [u8],
}

impl ImageTex<'_> {
    /// The texel index along an axis of `n` texels, for the coordinate `c` (repeat addressing, nearest).
    pub fn wrap_index(c: f32, n: usize) -> usize {
        let f = c - c.floor();
        ((f * n as f32).floor() as usize).min(n - 1)
    }
}

impl Tex2D for ImageTex<'_> {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (Self::wrap_index(u, self.width), Self::wrap_index(v, self.height));
        let i = (y * self.width + x) * 4;
        [0, 1, 2, 3].map(|k| self.rgba[i + k] as f32 / 255.0)
    }
}

/// The largest constant register the 40 passes use, as a check of the block size.
pub fn max_register() -> u32 {
    MAX_DYE_REGISTER
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_ref::Tex2D;

    struct Flat([f32; 4]);
    impl Tex2D for Flat {
        fn sample(&self, _u: f32, _v: f32) -> [f32; 4] {
            self.0
        }
    }

    /// A draw with every parameter set to a non-zero value (the preshaders take reciprocals of image sizes and rects).
    fn sample_draw() -> DyeDraw {
        let mut d = DyeDraw::default();
        d.set("uColor", [0.2, 0.6, 0.9, 1.0]).unwrap();
        d.set("uDirection", [1.0, 0.0, 0.0, 0.0]).unwrap();
        d.set("uDrawPosition", [120.0, 80.0, 0.0, 0.0]).unwrap();
        d.set("uImageSize0", [64.0, 32.0, 0.0, 0.0]).unwrap();
        d.set("uImageSize1", [48.0, 24.0, 0.0, 0.0]).unwrap();
        d.set("uLightSource", [0.5, 0.25, 0.75, 1.0]).unwrap();
        d.set("uOpacity", [0.8, 0.0, 0.0, 0.0]).unwrap();
        d.set("uRotation", [0.5, 0.0, 0.0, 0.0]).unwrap();
        d.set("uSaturation", [0.5, 0.0, 0.0, 0.0]).unwrap();
        d.set("uSecondaryColor", [0.9, 0.1, 0.4, 1.0]).unwrap();
        d.set("uShaderSpecificData", [1.0, 2.0, 3.0, 12.0]).unwrap();
        d.set("uSourceRect", [10.0, 4.0, 16.0, 8.0]).unwrap();
        d.set("uTargetPosition", [300.0, 200.0, 0.0, 0.0]).unwrap();
        d.set("uTime", [12.5, 0.0, 0.0, 0.0]).unwrap();
        d
    }

    #[test]
    fn every_pass_parses_and_its_block_fits() {
        assert_eq!(DYE_PASSES.len(), 40);
        assert!(max_register() < 16, "the block holds 16 constant registers");
        for pass in DYE_PASSES.iter() {
            let block = dye_block(pass, &sample_draw()).unwrap_or_else(|e| panic!("{e}"));
            assert!(block.iter().flatten().all(|v| v.is_finite()), "{} has a non-finite constant", pass.name);
            program(pass, &block).unwrap_or_else(|e| panic!("{e}"));
        }
    }

    #[test]
    fn a_colour_parameter_lands_in_its_uniform_register() {
        // ArmorColored (object 4): uColor is c3 (the CTAB), so the block's c3 is the parameter itself.
        let pass = dye_pass("ArmorColored").expect("ArmorColored is a dye pass");
        let block = dye_block(pass, &sample_draw()).unwrap();
        assert_eq!(block[3], [0.2, 0.6, 0.9, 1.0]);
        // c0.xyz = 1 - uColor.xyz (the preshader), so the preshader wrote 1 - 0.2 etc. in f64, stored as f32.
        assert!((block[0][0] - 0.8).abs() < 1e-7 && (block[0][1] - 0.4).abs() < 1e-7 && (block[0][2] - 0.1).abs() < 1e-7);
    }

    #[test]
    fn a_changed_parameter_changes_the_block() {
        // Negative control: a moved parameter (the saturation) changes the registers that the preshader derives from it.
        let pass = dye_pass("ArmorColored").unwrap();
        let a = dye_block(pass, &sample_draw()).unwrap();
        let mut moved = sample_draw();
        moved.set("uSaturation", [0.25, 0.0, 0.0, 0.0]).unwrap();
        let b = dye_block(pass, &moved).unwrap();
        assert_ne!(a, b, "the block must follow the saturation (the preshader reads it)");
    }

    #[test]
    fn the_cpu_run_gives_a_colour_for_a_texel() {
        let pass = dye_pass("ArmorColored").unwrap();
        let block = dye_block(pass, &sample_draw()).unwrap();
        let out = run_dye(pass, &block, [1.0; 4], [0.5, 0.5], &Flat([0.5, 0.5, 0.5, 1.0]), &Flat([1.0; 4])).unwrap();
        assert_eq!(out[3], 255, "the alpha of an opaque texel stays opaque");
    }

    #[test]
    fn the_image_repeats_and_samples_nearest() {
        // A 4 x 1 image: texels 0..3 with red = index. Coordinates wrap (1.25 is 0.25, -0.25 is 0.75) and floor to a texel.
        let rgba: Vec<u8> = (0..4u8).flat_map(|k| [k * 60, 0, 0, 255]).collect();
        let img = ImageTex { width: 4, height: 1, rgba: &rgba };
        assert_eq!(img.sample(0.3, 0.0)[0], 60.0 / 255.0, "0.3 * 4 = 1.2 floors to texel 1");
        assert_eq!(img.sample(1.25, 0.0)[0], img.sample(0.25, 0.0)[0], "repeat: 1.25 is 0.25");
        assert_eq!(img.sample(-0.25, 0.0)[0], img.sample(0.75, 0.0)[0], "repeat: -0.25 is 0.75");
        assert_eq!(ImageTex::wrap_index(1.0, 4), 0, "1.0 wraps to 0");
    }

    #[test]
    fn an_unknown_parameter_is_an_error() {
        assert!(DyeDraw::default().set("uNope", [0.0; 4]).is_err());
        assert!(DyeDraw::default().get("uNope").is_err());
    }
}
