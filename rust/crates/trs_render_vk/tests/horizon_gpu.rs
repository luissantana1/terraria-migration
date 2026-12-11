//! Plan 69, 7g1 c (GPU half): the port's `horizon_clouds.frag`, run on the device and read back, against vanilla's
//! `HorizonClouds` pixel shader run on the CPU from its disassembly (`trs_present::shader_ref`). Same input: a fixed 16 x 12
//! texture (exact texels, sampled at the texel centres), 5 vertex colours, and the second sampler's alpha `a` (4 values),
//! one sprite per (colour, a). The tolerance is one 8-bit step per channel (the device's float math and rounding).
//!
//! Needs a Vulkan device (`TRS_REQUIRE_GPU=1` makes a missing device a failure) and vanilla's disassembly:
//! `TRS_SHADER_ASM=<PixelShader.asm>` (written by `tools/shader-inventory.py`). Without it the test is skipped (or fails under
//! `TRS_REQUIRE_GPU=1`).
//!
//! Controls: a second frame with every alpha forced to 1 must differ from the reference where a < 1, and a sprite that names
//! an unknown pass must draw nothing and be counted in `sprites_no_pass`.

use trs_present::shader_ref::{horizon_clouds_port, PsProgram, Tex2D};
use trs_render::{Blend, FrameStatus, Renderer, Scene, ShaderId, Sprite, TextureData};
use trs_render_vk::{Options, VulkanRenderer};

const W: usize = 16;
const H: usize = 12;
const PAD: usize = 2;

fn texel_bytes(x: usize, y: usize) -> [u8; 4] {
    [(x * 16) as u8, (y * 16) as u8, (((x * 7 + y * 3) % 11) * 25) as u8, 255 - (((x * 5 + y * 13) % 9) * 20) as u8]
}

/// The texture with its padding (edge extrusion), as the atlas wants it.
fn texture() -> TextureData {
    let (pw, ph) = (W + 2 * PAD, H + 2 * PAD);
    let mut rgba = Vec::with_capacity(pw * ph * 4);
    for py in 0..ph {
        for px in 0..pw {
            let x = px.saturating_sub(PAD).min(W - 1);
            let y = py.saturating_sub(PAD).min(H - 1);
            rgba.extend_from_slice(&texel_bytes(x, y));
        }
    }
    TextureData { width: pw as u32, height: ph as u32, pad: PAD as u32, rgba }
}

/// The CPU view of the same texture: the exact texel under (u, v).
struct Exact;

impl Tex2D for Exact {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = ((u * W as f32).floor() as usize).min(W - 1);
        let y = ((v * H as f32).floor() as usize).min(H - 1);
        let b = texel_bytes(x, y);
        [b[0] as f32 / 255.0, b[1] as f32 / 255.0, b[2] as f32 / 255.0, b[3] as f32 / 255.0]
    }
}

/// `s1` for the reference: alpha `a` at (0.5, 0.5).
struct Second(f32);

impl Tex2D for Second {
    fn sample(&self, _u: f32, _v: f32) -> [f32; 4] {
        [0.0, 0.0, 0.0, self.0]
    }
}

const COLOURS: [[f32; 4]; 5] = [[1.0, 1.0, 1.0, 1.0], [0.5, 0.8, 0.2, 0.3], [0.0, 0.0, 0.0, 0.0], [1.0, 0.5, 0.25, 0.75], [0.9, 0.1, 0.4, 1.0]];
const ALPHAS: [f32; 4] = [0.0, 0.25, 0.5, 1.0];

/// (colour, a) of sprite k: colours outer, alphas inner.
fn case(k: usize) -> ([f32; 4], f32) {
    (COLOURS[k / ALPHAS.len()], ALPHAS[k % ALPHAS.len()])
}

fn sprite(tex: trs_render::TextureId, k: usize, a: f32, shader: ShaderId) -> Sprite {
    let (colour, _) = case(k);
    Sprite {
        texture: tex,
        src: [0.0, 0.0, W as f32, H as f32],
        dst: [16.0 * k as f32, 0.0, W as f32, H as f32],
        color: colour,
        corners: None,
        rot: 0.0,
        origin: [0.0; 2],
        flip_x: false,
        flip_y: false,
        blend: Blend::Alpha,
        shader,
        params: [a, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point,
    }
}

fn quantise(x: f32) -> i32 {
    (x.clamp(0.0, 1.0) * 255.0).round() as i32
}

/// The reference bytes of every pixel of sprite k, row by row, RGBA.
fn expected(prog: &PsProgram, k: usize) -> Vec<[i32; 4]> {
    let (colour, a) = case(k);
    let second = Second(a);
    let mut out = Vec::with_capacity(W * H);
    for y in 0..H {
        for x in 0..W {
            let uv = [(x as f32 + 0.5) / W as f32, (y as f32 + 0.5) / H as f32];
            let texel = Exact.sample(uv[0], uv[1]);
            let reference = prog.run(colour, uv, &[&Exact, &second]).expect("reference run");
            // The port's maths agrees with the reference (checked in trs_present's unit tests): both are reported here.
            let port = horizon_clouds_port(texel, colour, second.sample(0.5, 0.5)[3]);
            assert_eq!(reference, port, "reference and port maths differ at ({x}, {y})");
            out.push([quantise(reference[0]), quantise(reference[1]), quantise(reference[2]), quantise(reference[3])]);
        }
    }
    out
}

fn pixels_of(px: &[u8], x0: usize) -> Vec<[i32; 4]> {
    let stride = 320 * 4;
    let mut out = Vec::with_capacity(W * H);
    for y in 0..H {
        for x in 0..W {
            let i = y * stride + (x0 + x) * 4;
            out.push([px[i] as i32, px[i + 1] as i32, px[i + 2] as i32, px[i + 3] as i32]);
        }
    }
    out
}

#[test]
fn horizon_clouds_on_the_device_matches_vanilla_on_the_cpu() {
    let Ok(asm) = std::env::var("TRS_SHADER_ASM") else {
        if std::env::var("TRS_REQUIRE_GPU").as_deref() == Ok("1") {
            panic!("TRS_SHADER_ASM is not set (the vanilla disassembly)");
        }
        eprintln!("skipped: TRS_SHADER_ASM is not set");
        return;
    };
    let text = std::fs::read_to_string(&asm).expect("read the disassembly");
    let prog = PsProgram::from_disassembly(&text, 62).expect("HorizonClouds (object 62)");

    let mut r = match VulkanRenderer::new_headless(320, 12, Options { validation: true, vsync: false }) {
        Ok(r) => r,
        Err(e) => {
            if std::env::var("TRS_REQUIRE_GPU").as_deref() == Ok("1") {
                panic!("no Vulkan device: {e}");
            }
            eprintln!("skipped: no Vulkan device ({e})");
            return;
        }
    };
    let tex = r.add_texture(texture()).unwrap();
    let n = COLOURS.len() * ALPHAS.len();
    let sprites: Vec<Sprite> = (0..n).map(|k| sprite(tex, k, case(k).1, ShaderId::HORIZON_CLOUDS)).collect();
    let scene = Scene { clear_color: [0.0; 4], sprites: &sprites, misc: &[], screen: &[] };
    for _ in 0..2 {
        assert_eq!(r.render(&scene).unwrap(), FrameStatus::Rendered);
    }
    assert!(r.texture_ready(tex));
    let px = r.read_pixels().unwrap().expect("headless target");
    assert_eq!(px.len(), 320 * 12 * 4);
    assert_eq!(r.stats().sprites_no_pass, 0);

    let (mut pixels, mut exact, mut within_one, mut beyond) = (0usize, 0usize, 0usize, 0usize);
    let mut worst = 0i32;
    for k in 0..n {
        let want = expected(&prog, k);
        let got = pixels_of(&px, 16 * k);
        for (w, g) in want.iter().zip(&got) {
            pixels += 1;
            let d = (0..4).map(|c| (w[c] - g[c]).abs()).max().unwrap();
            worst = worst.max(d);
            match d {
                0 => exact += 1,
                1 => within_one += 1,
                _ => beyond += 1,
            }
        }
    }
    println!(
        "horizon_clouds GPU check: sprites {n}, pixels {pixels}, exact {exact}, within one 8-bit step {within_one}, \
         beyond one step {beyond}, worst step {worst}: {}",
        if beyond == 0 { "PASS" } else { "FAIL" }
    );
    assert_eq!(beyond, 0, "pixels off by more than one 8-bit step");

    // Control 1: every alpha forced to 1 must differ from the reference wherever a < 1.
    let forced: Vec<Sprite> = (0..n).map(|k| sprite(tex, k, 1.0, ShaderId::HORIZON_CLOUDS)).collect();
    r.render(&Scene { clear_color: [0.0; 4], sprites: &forced, misc: &[], screen: &[] }).unwrap();
    let px1 = r.read_pixels().unwrap().unwrap();
    let mut caught = 0usize;
    for k in 0..n {
        if case(k).1 >= 1.0 {
            continue;
        }
        let want = expected(&prog, k);
        let got = pixels_of(&px1, 16 * k);
        caught += want.iter().zip(&got).filter(|(w, g)| (0..4).any(|c| (w[c] - g[c]).abs() > 1)).count();
    }
    println!("negative control (every alpha forced to 1): mismatches beyond one step {caught}: {}", if caught > 0 { "caught" } else { "NOT caught" });
    assert!(caught > 0);

    // Control 2: an unknown pass draws nothing and is counted.
    let unknown = [sprite(tex, 0, 1.0, ShaderId(999))];
    let before = r.stats().sprites_no_pass;
    r.render(&Scene { clear_color: [0.0; 4], sprites: &unknown, misc: &[], screen: &[] }).unwrap();
    let px2 = r.read_pixels().unwrap().unwrap();
    assert!(px2.iter().all(|b| *b == 0), "a sprite with an unknown pass was drawn");
    assert_eq!(r.stats().sprites_no_pass, before + 1);
    println!("negative control (unknown pass): not drawn, counted in sprites_no_pass");
}
