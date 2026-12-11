//! Plan 69, L3 part 1: the real `HorizonClouds` (misc pass 58, a vertex pass; its pixel body is `technique 0, pass 58, state 1`
//! of the PixelShader disassembly) on the CPU, against the port's misc program (`misc_draw::run_misc`, generated from the same
//! body by tools/gen-misc-glsl.py). The reference runs the disassembly with the three CTAB registers set by hand
//! (c0 uColor, c1 uDrawPosition, c2 uShaderSpecificData); the port takes the same values as `MiscParams`.
//!
//! Usage: `misc_horizon_check -- <PixelShader.asm>`. Output: cases, mismatches (8-bit), and two negative controls that must fail.

use trs_present::misc_draw::{misc_pass_index, misc_registers, run_misc, MiscParams};
use trs_present::shader_ref::{target_byte, PsProgram, Tex2D};

/// A deterministic texture: both sides sample it the same way, so any function works.
struct Grid;

impl Tex2D for Grid {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (u * 16.0).floor() as i32;
        let y = (v * 12.0).floor() as i32;
        let h = ((x * 73 + y * 151 + 17).rem_euclid(97)) as f32 / 96.0;
        [h, 1.0 - h, h * 0.5 + 0.25, 0.25 + 0.75 * h]
    }
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: misc_horizon_check -- <PixelShader.asm>");
    let text = std::fs::read_to_string(&path).expect("read PixelShader.asm");
    let prog = PsProgram::from_disassembly_state(&text, 58, 1).expect("pass 58 state 1 (HorizonClouds pixel body)");
    let idx = misc_pass_index("HorizonClouds").expect("HorizonClouds is a misc pass");

    let cases = 20000;
    let mut rng = Lcg(20261211);
    let mut mismatches = 0usize;
    let mut controls = [0usize; 2];
    let mut max_diff = 0i32;
    for _ in 0..cases {
        let colour = [rng.next(), rng.next(), rng.next(), rng.next()];
        let t0 = [rng.next(), rng.next(), 0.0];
        let t1 = [rng.next() * 1200.0 - 100.0, rng.next() * 900.0 - 50.0];
        let params = MiscParams {
            color: [rng.next(), rng.next(), rng.next()],
            draw_position: [rng.next() * 1920.0, rng.next() * 1200.0],
            shader_specific_data: [rng.next() * 1920.0, rng.next() * 1200.0, rng.next(), 0.0],
            image_size0: [64.0, 32.0],
            ..MiscParams::default()
        };
        let sd = params.shader_specific_data;
        let reference = |vis_delta: f32| -> [u8; 4] {
            let mut p = prog.clone();
            p.set_const(0, [params.color[0], params.color[1], params.color[2], 0.0]);
            p.set_const(1, [params.draw_position[0], params.draw_position[1], 0.0, 0.0]);
            p.set_const(2, [sd[0], sd[1], sd[2] + vis_delta, sd[3]]);
            p.run_t(colour, &[[t0[0], t0[1], 0.0, 0.0], [t1[0], t1[1], 0.0, 0.0]], &[&Grid]).expect("reference run").map(target_byte)
        };
        let regs = misc_registers(idx, &params).expect("registers");
        let port = run_misc(idx, &regs, colour, t0, t1, [&Grid, &Grid, &Grid]).expect("port run");
        let want = reference(0.0);
        for k in 0..4 {
            let d = (want[k] as i32 - port[k] as i32).abs();
            max_diff = max_diff.max(d);
        }
        if want != port {
            mismatches += 1;
        }
        // Negative controls: a moved visibility (c2.z) and a moved colour (c0) must be caught.
        if reference(0.1) != port {
            controls[0] += 1;
        }
        let mut bad = prog.clone();
        bad.set_const(0, [params.color[0] + 0.2, params.color[1], params.color[2], 0.0]);
        bad.set_const(1, [params.draw_position[0], params.draw_position[1], 0.0, 0.0]);
        bad.set_const(2, sd);
        let bad_out = bad.run_t(colour, &[[t0[0], t0[1], 0.0, 0.0], [t1[0], t1[1], 0.0, 0.0]], &[&Grid]).expect("control run").map(target_byte);
        if bad_out != port {
            controls[1] += 1;
        }
    }
    let pass = mismatches == 0 && controls[0] > 0 && controls[1] > 0;
    println!(
        "HorizonClouds (pass 58, state 1): cases {cases}, mismatches {mismatches}, max byte diff {max_diff}; \
         controls caught: visibility {}/{cases}, colour {}/{cases}: {}",
        controls[0],
        controls[1],
        if pass { "PASS" } else { "FAIL" }
    );
    if !pass {
        std::process::exit(1);
    }
}
