//! Plan 69, 7g2 c (GPU half): the TileShader passes the port draws (`shaders/tile/pNN.frag`, generated from vanilla's
//! disassembly by tools/gen-tile-shader-glsl.py), run on the device and read back, against the same passes run on the CPU
//! from the disassembly (`trs_present::shader_ref`, `run_paint`: the colour input white, the output written to an 8-bit
//! target). One family per test: A (passes 0-27), B (28-39, the grass passes that read the six settings), C (40-43).
//!
//! Each pass gets sprites over a fixed 16 x 12 texture, with the vanilla settings sets (B) and two tints. The expected pixel
//! is the 8-bit target times the tint, rounded. The tolerance is one 8-bit step per channel (as the HorizonClouds check):
//! a pixel beyond one step fails.
//!
//! Needs a Vulkan device (`TRS_REQUIRE_GPU=1` makes a missing device a failure) and `TRS_TILE_ASM=<TileShader.asm>`
//! (`~/.cache/xnb-shaders/work-7g1b/TileShader.asm`, written by the 7g1 b extraction). Without it the tests are skipped.
//!
//! Controls, every family: the texture shifted by one texel must differ from the reference (caught); a sprite that names an
//! unknown pass draws nothing and is counted in `sprites_no_pass`. Family B also: the same sprites with the settings zeroed
//! must differ (the settings are read).

use std::ops::RangeInclusive;

use trs_present::shader_ref::{target_byte, LeafUniforms, PsProgram, Tex2D};
use trs_render::{Blend, FrameStatus, Renderer, Scene, ShaderId, Sprite, TextureData};
use trs_render_vk::{Options, VulkanRenderer};

const W: usize = 16;
const H: usize = 12;
const PAD: usize = 2;

/// The texel at (x, y): varied channels, some grey texels (equal channels), alpha below 255 in places.
fn texel_bytes(x: usize, y: usize) -> [u8; 4] {
    let k = y * W + x;
    if k % 13 == 0 {
        let g = ((k * 17) % 256) as u8;
        return [g, g, g, 255];
    }
    [((k * 37 + 11) % 256) as u8, ((k * 91 + 53) % 256) as u8, ((k * 151 + 7) % 256) as u8, (255 - (k * 23) % 200) as u8]
}

/// The texture with its padding (edge extrusion), shifted by `shift` texels for the control.
fn texture(shift: usize) -> TextureData {
    let (pw, ph) = (W + 2 * PAD, H + 2 * PAD);
    let mut rgba = Vec::with_capacity(pw * ph * 4);
    for py in 0..ph {
        for px in 0..pw {
            let x = (px.saturating_sub(PAD) + shift).min(W - 1);
            let y = py.saturating_sub(PAD).min(H - 1);
            rgba.extend_from_slice(&texel_bytes(x, y));
        }
    }
    TextureData { width: pw as u32, height: ph as u32, pad: PAD as u32, rgba }
}

/// The CPU view of the same texture: the exact texel under (u, v), as the reference samples it.
struct Exact {
    shift: usize,
}

impl Tex2D for Exact {
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (((u * W as f32).floor().max(0.0) as usize) + self.shift).min(W - 1);
        let y = ((v * H as f32).floor().max(0.0) as usize).min(H - 1);
        let b = texel_bytes(x, y);
        [b[0] as f32 / 255.0, b[1] as f32 / 255.0, b[2] as f32 / 255.0, b[3] as f32 / 255.0]
    }
}

/// The settings sets the port's grass passes are drawn with (vanilla's `TreePaintSystemData` values, a spread of them).
const SETS: [LeafUniforms; 4] = [
    LeafUniforms { min_hue: 0.03, max_hue: 0.08, min_sat: 0.38, max_sat: 0.53, hue_test_offset: 0.0, invert: true },
    LeafUniforms { min_hue: 0.42, max_hue: 0.55, min_sat: 0.2, max_sat: 0.27, hue_test_offset: 0.5, invert: true },
    LeafUniforms { min_hue: 0.5, max_hue: 0.8333333, min_sat: 0.0, max_sat: 1.0, hue_test_offset: 0.0, invert: false },
    LeafUniforms { min_hue: 0.0, max_hue: 1.0, min_sat: 0.0, max_sat: 0.0027777778, hue_test_offset: 0.0, invert: true },
];
const TINTS: [[f32; 4]; 2] = [[1.0, 1.0, 1.0, 1.0], [0.5, 0.8, 0.2, 0.3]];

/// One sprite of the check: pass `pass`, settings `set`, tint `tint`, the texture shifted by `shift`.
#[derive(Clone, Copy)]
struct Case {
    pass: u16,
    set: usize,
    tint: usize,
}

fn cases(passes: RangeInclusive<u16>) -> Vec<Case> {
    let mut out = Vec::new();
    for pass in passes {
        for set in 0..SETS.len() {
            for tint in 0..TINTS.len() {
                out.push(Case { pass, set, tint });
            }
        }
    }
    out
}

fn sprite(tex: trs_render::TextureId, k: usize, c: Case, with_params: bool) -> Sprite {
    let mut params = [0.0f32; 8];
    if with_params {
        let s = SETS[c.set];
        params = [s.min_hue, s.max_hue, s.min_sat, s.max_sat, s.hue_test_offset, if s.invert { 1.0 } else { 0.0 }, 0.0, 0.0];
    }
    Sprite {
        texture: tex,
        src: [0.0, 0.0, W as f32, H as f32],
        dst: [(W * k) as f32, 0.0, W as f32, H as f32],
        color: TINTS[c.tint],
        corners: None,
        rot: 0.0,
        origin: [0.0; 2],
        flip_x: false,
        flip_y: false,
        blend: Blend::Alpha,
        shader: ShaderId::tile(c.pass),
        params,
        dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point,
    }
}

fn quantise(x: f32) -> i32 {
    (x.clamp(0.0, 1.0) * 255.0).round() as i32
}

/// The reference bytes of every pixel of a case: the pass on the CPU with the case's settings (`run_paint`, an 8-bit target),
/// times the tint, rounded. `shift` moves the texture the reference samples (0 for the check).
fn expected(progs: &[PsProgram], c: Case, shift: usize) -> Vec<[i32; 4]> {
    let mut prog = progs[c.pass as usize].clone();
    SETS[c.set].apply(&mut prog);
    let tex = Exact { shift };
    let mut out = Vec::with_capacity(W * H);
    for y in 0..H {
        for x in 0..W {
            let uv = [(x as f32 + 0.5) / W as f32, (y as f32 + 0.5) / H as f32];
            let target = prog.run_paint(uv, &tex).expect("reference run");
            let mut px = [0i32; 4];
            for ch in 0..4 {
                px[ch] = quantise(target_byte_f(target[ch]) * TINTS[c.tint][ch]);
            }
            out.push(px);
        }
    }
    out
}

/// A target byte as a value in 0-1.
fn target_byte_f(b: u8) -> f32 {
    b as f32 / 255.0
}

fn pixels_of(px: &[u8], stride_px: usize, x0: usize) -> Vec<[i32; 4]> {
    let stride = stride_px * 4;
    let mut out = Vec::with_capacity(W * H);
    for y in 0..H {
        for x in 0..W {
            let i = y * stride + (x0 + x) * 4;
            out.push([px[i] as i32, px[i + 1] as i32, px[i + 2] as i32, px[i + 3] as i32]);
        }
    }
    out
}

fn tile_asm() -> Option<String> {
    let Ok(path) = std::env::var("TRS_TILE_ASM") else {
        if std::env::var("TRS_REQUIRE_GPU").as_deref() == Ok("1") {
            panic!("TRS_TILE_ASM is not set (the vanilla TileShader disassembly)");
        }
        eprintln!("skipped: TRS_TILE_ASM is not set");
        return None;
    };
    Some(std::fs::read_to_string(path).expect("read the disassembly"))
}

/// Runs one family on the device and checks it. Returns the counts printed on the line.
fn check_family(label: &str, passes: RangeInclusive<u16>) {
    let Some(text) = tile_asm() else { return };
    let list = cases(passes.clone());
    let n = list.len();
    let mut r = match VulkanRenderer::new_headless((W * n) as u32, H as u32, Options { validation: true, vsync: false }) {
        Ok(r) => r,
        Err(e) => {
            if std::env::var("TRS_REQUIRE_GPU").as_deref() == Ok("1") {
                panic!("no Vulkan device: {e}");
            }
            eprintln!("skipped: no Vulkan device ({e})");
            return;
        }
    };
    // The reference programs, one per pass, built once (the settings are loaded per case).
    let progs: Vec<PsProgram> = (0..=43u16).map(|p| PsProgram::from_disassembly(&text, p as u32).unwrap_or_else(|e| panic!("pass {p}: {e}"))).collect();
    let tex = r.add_texture(texture(0)).unwrap();
    let sprites: Vec<Sprite> = list.iter().enumerate().map(|(k, c)| sprite(tex, k, *c, true)).collect();
    let scene = Scene { clear_color: [0.0; 4], sprites: &sprites, misc: &[], screen: &[] };
    for _ in 0..2 {
        assert_eq!(r.render(&scene).unwrap(), FrameStatus::Rendered);
    }
    assert!(r.texture_ready(tex));
    let px = r.read_pixels().unwrap().expect("headless target");
    assert_eq!(r.stats().sprites_no_pass, 0, "a tile pass was not built");

    let (mut pixels, mut exact, mut within_one, mut beyond, mut worst) = (0usize, 0usize, 0usize, 0usize, 0i32);
    let mut per_pass: std::collections::BTreeMap<u16, (usize, Option<String>)> = Default::default();
    for (k, c) in list.iter().enumerate() {
        let want = expected(&progs, *c, 0);
        let got = pixels_of(&px, W * n, W * k);
        for (i, (w, g)) in want.iter().zip(&got).enumerate() {
            pixels += 1;
            let d = (0..4).map(|ch| (w[ch] - g[ch]).abs()).max().unwrap();
            worst = worst.max(d);
            match d {
                0 => exact += 1,
                1 => within_one += 1,
                _ => {
                    beyond += 1;
                    let e = per_pass.entry(c.pass).or_insert((0, None));
                    e.0 += 1;
                    if e.1.is_none() {
                        e.1 = Some(format!("set {} tint {} pixel ({}, {}): want {:?} got {:?}", c.set, c.tint, i % W, i / W, w, g));
                    }
                }
            }
        }
    }
    for (pass, (count, first)) in &per_pass {
        println!("  pass {pass}: {count} pixels beyond one step; first: {}", first.clone().unwrap_or_default());
    }
    println!(
        "tile family {label} GPU check: passes {}, sprites {n}, pixels {pixels}, exact {exact}, within one 8-bit step {within_one}, \
         beyond one step {beyond}, worst step {worst}: {}",
        passes.end() - passes.start() + 1,
        if beyond == 0 { "PASS" } else { "FAIL" }
    );
    assert_eq!(beyond, 0, "family {label}: pixels off by more than one 8-bit step");

    // Control 1: the texture shifted by one texel must differ from the reference (the check sees a wrong texel).
    let mut r2 = VulkanRenderer::new_headless((W * n) as u32, H as u32, Options { validation: false, vsync: false }).unwrap();
    let tex2 = r2.add_texture(texture(1)).unwrap();
    let sprites2: Vec<Sprite> = list.iter().enumerate().map(|(k, c)| sprite(tex2, k, *c, true)).collect();
    r2.render(&Scene { clear_color: [0.0; 4], sprites: &sprites2, misc: &[], screen: &[] }).unwrap();
    let px2 = r2.read_pixels().unwrap().unwrap();
    let mut caught = 0usize;
    for (k, c) in list.iter().enumerate() {
        let want = expected(&progs, *c, 0);
        let got = pixels_of(&px2, W * n, W * k);
        caught += want.iter().zip(&got).filter(|(w, g)| (0..4).any(|ch| (w[ch] - g[ch]).abs() > 1)).count();
    }
    println!("negative control ({label}, texture shifted one texel): mismatches beyond one step {caught}: {}", if caught > 0 { "caught" } else { "NOT caught" });
    assert!(caught > 0);

    // Control 2 (family B only): the settings zeroed must change the output where the settings matter.
    if passes.contains(&28) {
        let zeroed: Vec<Sprite> = list.iter().enumerate().map(|(k, c)| sprite(tex, k, *c, false)).collect();
        r2.render(&Scene { clear_color: [0.0; 4], sprites: &zeroed, misc: &[], screen: &[] }).unwrap();
        let px3 = r2.read_pixels().unwrap().unwrap();
        let mut moved = 0usize;
        for (k, c) in list.iter().enumerate() {
            let want = expected(&progs, *c, 0);
            let got = pixels_of(&px3, W * n, W * k);
            moved += want.iter().zip(&got).filter(|(w, g)| (0..4).any(|ch| (w[ch] - g[ch]).abs() > 1)).count();
        }
        println!("negative control (family {label}, settings zeroed): mismatches beyond one step {moved}: {}", if moved > 0 { "caught" } else { "NOT caught" });
        assert!(moved > 0);
    }

    // Control 3: a sprite that names an unknown pass draws nothing and is counted.
    let mut unknown = sprite(tex, 0, list[0], true);
    unknown.shader = ShaderId(999);
    let before = r.stats().sprites_no_pass;
    r.render(&Scene { clear_color: [0.0; 4], sprites: &[unknown], misc: &[], screen: &[] }).unwrap();
    let px4 = r.read_pixels().unwrap().unwrap();
    assert!(px4.iter().all(|b| *b == 0), "a sprite with an unknown pass was drawn");
    assert_eq!(r.stats().sprites_no_pass, before + 1);
}

#[test]
fn tile_family_a_on_the_device_matches_vanilla_on_the_cpu() {
    check_family("A (passes 0-27)", 0..=27);
}

#[test]
fn tile_family_b_on_the_device_matches_vanilla_on_the_cpu() {
    check_family("B (passes 28-39, grass)", 28..=39);
}

#[test]
fn tile_family_c_on_the_device_matches_vanilla_on_the_cpu() {
    check_family("C (passes 40-43)", 40..=43);
}
