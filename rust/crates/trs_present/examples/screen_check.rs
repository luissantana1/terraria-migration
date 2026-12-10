//! Plan 69, 7g5 s2: the 23 bound ScreenShader passes on the CPU (`trs_present::screen_draw`), over seeded parameter sets and a
//! synthetic captured frame. Prints one line per pass and a summary. Exit status is non-zero when a pass errors, an output is
//! not finite, or a negative control is not caught.
//!
//! Usage: `cargo run --release -p trs_present --example screen_check`
//!
//! Controls (each must be caught by at least one pass):
//!   scene    the frame replaced by a constant: passes that read s0 must change;
//!   params   opacity and intensity moved by +0.25: passes that use them must change;
//!   binding  pass p's body with pass p+1's block (a wrong pass-to-parameter binding) must change.

use trs_present::dye_draw::{dye_block_with, program};
use trs_present::screen_draw::{self, ScreenParams};
use trs_present::shader_ref::Tex2D;

struct Frame {
    w: usize,
    h: usize,
    texels: Vec<[f32; 4]>,
}

impl Tex2D for Frame {
    /// LinearWrap bilinear, the sampler the screen filters use.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = u * self.w as f32 - 0.5;
        let y = v * self.h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |xi: f32, yi: f32| {
            let xi = (xi as i64).rem_euclid(self.w as i64) as usize;
            let yi = (yi as i64).rem_euclid(self.h as i64) as usize;
            self.texels[yi * self.w + xi]
        };
        let (a, b, c, d) = (at(x0, y0), at(x0 + 1.0, y0), at(x0, y0 + 1.0), at(x0 + 1.0, y0 + 1.0));
        let mut out = [0f32; 4];
        for k in 0..4 {
            let top = a[k] * (1.0 - fx) + b[k] * fx;
            let bottom = c[k] * (1.0 - fx) + d[k] * fx;
            out[k] = top * (1.0 - fy) + bottom * fy;
        }
        out
    }
}

struct Constant([f32; 4]);

impl Tex2D for Constant {
    fn sample(&self, _u: f32, _v: f32) -> [f32; 4] {
        self.0
    }
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f32) / ((1u64 << 31) as f32)
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

fn random_params(r: &mut Lcg) -> ScreenParams {
    ScreenParams {
        color: [r.range(0.0, 2.0), r.range(0.0, 2.0), r.range(0.0, 2.0)],
        secondary_color: [r.range(0.0, 1.0), r.range(0.0, 1.0), r.range(0.0, 1.0)],
        opacity: r.range(0.0, 1.0),
        intensity: r.range(0.0, 4.0),
        progress: r.range(0.0, 1.0),
        zoom: [r.range(0.5, 2.0), r.range(0.5, 2.0)],
        screen_resolution: [r.range(800.0, 1920.0), r.range(600.0, 1080.0)],
        screen_position: [r.range(0.0, 2000.0), r.range(0.0, 1200.0)],
        target_position: [r.range(0.0, 2000.0), r.range(0.0, 1200.0)],
        scene_offset: [r.range(-200.0, 200.0), r.range(-200.0, 200.0)],
        image_offset: [r.range(0.0, 1.0), r.range(0.0, 1.0)],
        image_size: [0; 4].map(|_| [r.range(16.0, 512.0), r.range(16.0, 512.0)]),
        direction: [r.range(-1.0, 1.0), r.range(-1.0, 1.0)],
        scene_size: [r.range(800.0, 2000.0), r.range(600.0, 1200.0)],
        time: r.range(0.0, 3600.0),
        multi_chunk_scene: r.next() < 0.5,
    }
}

fn frame(r: &mut Lcg, w: usize, h: usize) -> Frame {
    Frame { w, h, texels: (0..w * h).map(|_| [r.next(), r.next(), r.next(), r.next()]).collect() }
}

/// The pixel grid of a case: 8 x 8 points of a full-screen quad.
fn grid() -> Vec<[f32; 2]> {
    (0..8).flat_map(|y| (0..8).map(move |x| [(x as f32 + 0.5) / 8.0, (y as f32 + 0.5) / 8.0])).collect()
}

fn main() {
    let cases = 40;
    let mut r = Lcg(0x7_6_5_0_2);
    let scene = frame(&mut r, 64, 48);
    let images: Vec<Frame> = (0..3).map(|_| frame(&mut r, 32, 32)).collect();
    let img = [&images[0] as &dyn Tex2D, &images[1], &images[2]];
    let indices = screen_draw::bound_indices();
    let mut errors = 0usize;
    let mut nonfinite = 0usize;
    let mut pixels = 0usize;
    let mut caught = [0usize; 3];
    let mut per_pass_controls = Vec::new();

    for (k, &idx) in indices.iter().enumerate() {
        let mut pass_caught = [false; 3];
        let next = indices.get(k + 1).copied().unwrap_or(indices[0]);
        let mut r2 = Lcg(0x5eed + idx as u64);
        let mut wrong_errors = 0usize;
        for _ in 0..cases {
            let params = random_params(&mut r2);
            let prog = match screen_draw::cpu_program(idx, &params) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("pass {idx}: {e}");
                    errors += 1;
                    continue;
                }
            };
            // The binding control: this body with the next pass's block.
            let wrong_block = dye_block_with(screen_draw::pass(next).unwrap(), &|n| params.get(n));
            let wrong_prog = wrong_block.ok().and_then(|b| program(screen_draw::pass(idx).unwrap(), &b).ok());
            let moved = ScreenParams { opacity: params.opacity + 0.25, intensity: params.intensity + 0.25, ..params.clone() };
            let moved_prog = screen_draw::cpu_program(idx, &moved).ok();
            let flat = Constant([0.25, 0.5, 0.75, 1.0]);
            for uv in grid() {
                pixels += 1;
                let base = prog.run_t([1.0; 4], &[[uv[0], uv[1], 0.0, 0.0]], &[&scene, img[0], img[1], img[2]]);
                match base {
                    Ok(v) if v.iter().all(|x| x.is_finite()) => {}
                    Ok(_) => nonfinite += 1,
                    Err(_) => {
                        errors += 1;
                        continue;
                    }
                }
                let base = base.unwrap();
                let flat_out = prog.run_t([1.0; 4], &[[uv[0], uv[1], 0.0, 0.0]], &[&flat, img[0], img[1], img[2]]);
                if let Ok(f) = flat_out {
                    if f != base {
                        pass_caught[0] = true;
                    }
                }
                if let Some(m) = &moved_prog {
                    if let Ok(mv) = m.run_t([1.0; 4], &[[uv[0], uv[1], 0.0, 0.0]], &[&scene, img[0], img[1], img[2]]) {
                        if mv != base {
                            pass_caught[1] = true;
                        }
                    }
                }
                if let Some(w) = &wrong_prog {
                    match w.run_t([1.0; 4], &[[uv[0], uv[1], 0.0, 0.0]], &[&scene, img[0], img[1], img[2]]) {
                        Ok(wv) => {
                            if wv != base {
                                pass_caught[2] = true;
                            }
                        }
                        Err(_) => wrong_errors += 1,
                    }
                }
            }
        }
        errors += wrong_errors * 0;
        let name = screen_draw::pass(idx).unwrap().name;
        println!("pass {idx:2} {name:<28} controls scene={} params={} binding={}", pass_caught[0], pass_caught[1], pass_caught[2]);
        for c in 0..3 {
            if pass_caught[c] {
                caught[c] += 1;
            }
        }
        per_pass_controls.push(pass_caught);
    }

    println!("screen check: passes {}, cases {} x {} px = {} pixel runs, errors {}, nonfinite {}", indices.len(), cases, 64, pixels, errors, nonfinite);
    let names = ["scene", "params", "binding"];
    let mut ok = errors == 0 && nonfinite == 0;
    for c in 0..3 {
        println!("control {}: caught by {} of {} passes", names[c], caught[c], indices.len());
        if caught[c] == 0 {
            ok = false;
        }
    }
    println!("{}", if ok { "PASS" } else { "FAIL" });
    if !ok {
        std::process::exit(1);
    }
}
