//! Plan 69, 7g1 c: the shader check harness for one pass. The reference is vanilla's pixel shader, run on the CPU from its
//! disassembly (`trs_present::shader_ref`); the port is the same maths as the pass's GLSL (`shader_ref::horizon_clouds_port`).
//! Both get the same inputs: the same sampled texel (a fixed synthetic texture, bilinear, wrap), the same vertex colour, and
//! the same second sampler (`s1`, whose alpha at (0.5, 0.5) is the input of the pass; vanilla's value there is the device's
//! residual binding, see plan 69 "7g1 c status").
//!
//! Usage: `cargo run --release -p trs_present --example shader_check -- <PixelShader.asm> [pass name]`
//! (the disassembly is written by `tools/shader-inventory.py`; the default pass is `LensFlare`, the body 7g1 filed as HorizonClouds; 7g4 s1).
//!
//! Tolerance: 1e-6 absolute per channel (f32; the port runs the same operations in the same order, so the expected
//! difference is zero), and the 8-bit value (x * 255, rounded) must be equal. Three negative controls must each report
//! mismatches: a port without the second alpha, a port that takes the alpha from the texel, and a port that samples `s1`
//! at (0, 0) instead of (0.5, 0.5). Exit status is non-zero when the pass fails or a control does not fail.

use trs_present::shader_ref::{horizon_clouds_port, PsProgram, Tex2D};

const TOLERANCE: f32 = 1e-6;

/// A synthetic texture (w x h), sampled bilinearly with wrap-around (`LinearWrap`).
struct Texture {
    w: usize,
    h: usize,
    texels: Vec<[f32; 4]>,
}

impl Texture {
    fn new(w: usize, h: usize) -> Texture {
        let mut texels = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let r = x as f32 / (w - 1) as f32;
                let g = y as f32 / (h - 1) as f32;
                let b = ((x * 7 + y * 3) % 11) as f32 / 10.0;
                let a = ((x * 5 + y * 13) % 9) as f32 / 8.0;
                texels.push([r, g, b, a]);
            }
        }
        Texture { w, h, texels }
    }
}

impl Tex2D for Texture {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = u * self.w as f32 - 0.5;
        let y = v * self.h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let wrap = |i: f32, n: usize| -> usize { (i as i64).rem_euclid(n as i64) as usize };
        let (x0i, x1i) = (wrap(x0, self.w), wrap(x0 + 1.0, self.w));
        let (y0i, y1i) = (wrap(y0, self.h), wrap(y0 + 1.0, self.h));
        let t = |xi: usize, yi: usize| self.texels[yi * self.w + xi];
        let mut out = [0f32; 4];
        for c in 0..4 {
            let top = t(x0i, y0i)[c] * (1.0 - fx) + t(x1i, y0i)[c] * fx;
            let bottom = t(x0i, y1i)[c] * (1.0 - fx) + t(x1i, y1i)[c] * fx;
            out[c] = top * (1.0 - fy) + bottom * fy;
        }
        out
    }
}

/// `s1`: alpha `a` at (0.5, 0.5), falling off away from the centre, so a sample at another point differs.
struct SecondSampler {
    alpha: f32,
}

impl Tex2D for SecondSampler {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let falloff = 1.0 - 0.5 * ((u - 0.5).abs() + (v - 0.5).abs());
        [0.3, 0.6, 0.9, self.alpha * falloff]
    }
}

fn pass_object(text: &str, pass: &str) -> Result<u32, String> {
    let at = text.find(&format!("    pass {pass}\n")).ok_or_else(|| format!("pass {pass} not in the disassembly"))?;
    let block = &text[at..];
    let key = "PixelShader = <object id ";
    let k = block.find(key).ok_or("no PixelShader in the pass")?;
    let digits: String = block[k + key.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().map_err(|_| "bad object id".to_string())
}

fn pass_index(text: &str, pass: &str) -> Result<u32, String> {
    let at = text.find(&format!("    pass {pass}\n")).ok_or_else(|| format!("pass {pass} not in the disassembly"))?;
    Ok(text[..at].matches("    pass ").count() as u32)
}

fn quantise(x: f32) -> i32 {
    (x.clamp(0.0, 1.0) * 255.0).round() as i32
}

/// Runs one variant over the grid: returns (cases, mismatches of the value beyond tolerance, max abs difference).
fn sweep(prog: &PsProgram, tex: &Texture, variant: &dyn Fn(&Texture, [f32; 2], [f32; 4], f32, [f32; 2]) -> [f32; 4]) -> (usize, usize, f32) {
    let colours: [[f32; 4]; 5] = [[1.0, 1.0, 1.0, 1.0], [0.5, 0.8, 0.2, 0.3], [0.0, 0.0, 0.0, 0.0], [1.0, 0.5, 0.25, 0.75], [0.9, 0.1, 0.4, 1.0]];
    let alphas = [0.0f32, 0.25, 0.5, 1.0];
    let mut cases = 0usize;
    let mut bad = 0usize;
    let mut worst = 0f32;
    for i in 0..=32 {
        for j in 0..=32 {
            let uv = [i as f32 / 32.0, j as f32 / 32.0];
            for colour in colours {
                for a in alphas {
                    let second = SecondSampler { alpha: a };
                    let reference = prog.run(colour, uv, &[tex, &second]).expect("reference run");
                    let port = variant(tex, uv, colour, a, uv);
                    cases += 1;
                    let mut differs = false;
                    for c in 0..4 {
                        let d = (reference[c] - port[c]).abs();
                        worst = worst.max(d);
                        if d > TOLERANCE || quantise(reference[c]) != quantise(port[c]) {
                            differs = true;
                        }
                    }
                    if differs {
                        bad += 1;
                    }
                }
            }
        }
    }
    (cases, bad, worst)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let asm_path = args.get(1).expect("usage: shader_check <PixelShader.asm> [pass]");
    let pass = args.get(2).map(String::as_str).unwrap_or("LensFlare");
    let text = std::fs::read_to_string(asm_path).expect("read the disassembly");
    // The disassembly's `technique 0, pass N` headers number the passes by their index in the technique, not by the printed
    // object id (7g4 s1 found the two had been mixed up); `from_disassembly` takes that index.
    let object = pass_index(&text, pass).expect("pass index");
    let prog = PsProgram::from_disassembly(&text, object).expect("read the pass");
    let tex = Texture::new(16, 12);

    let (cases, bad, worst) = sweep(&prog, &tex, &|t, uv, colour, a, _| {
        let second = SecondSampler { alpha: a };
        horizon_clouds_port(t.sample(uv[0], uv[1]), colour, second.sample(0.5, 0.5)[3])
    });
    let verdict = if bad == 0 { "PASS" } else { "FAIL" };
    println!("shader check {pass} (pass index {object}): cases {cases}, mismatches {bad}, max abs diff {worst:e}, tolerance {TOLERANCE:e}: {verdict}");
    let mut ok = bad == 0;

    let controls: [(&str, Box<dyn Fn(&Texture, [f32; 2], [f32; 4], f32, [f32; 2]) -> [f32; 4]>); 3] = [
        ("port without the second alpha", Box::new(|t, uv, colour, _a, _| horizon_clouds_port(t.sample(uv[0], uv[1]), colour, 1.0))),
        (
            "port with the alpha from the texel",
            Box::new(|t, uv, colour, _a, _| {
                let texel = t.sample(uv[0], uv[1]);
                horizon_clouds_port(texel, colour, texel[3])
            }),
        ),
        (
            "port sampling s1 at (0, 0)",
            Box::new(|t, uv, colour, a, _| {
                let second = SecondSampler { alpha: a };
                horizon_clouds_port(t.sample(uv[0], uv[1]), colour, second.sample(0.0, 0.0)[3])
            }),
        ),
    ];
    for (name, variant) in controls.iter() {
        let (c, b, _) = sweep(&prog, &tex, variant.as_ref());
        let caught = b > 0;
        println!("negative control ({name}): cases {c}, mismatches {b}: {}", if caught { "caught" } else { "NOT caught" });
        ok &= caught;
    }
    if !ok {
        std::process::exit(1);
    }
}
