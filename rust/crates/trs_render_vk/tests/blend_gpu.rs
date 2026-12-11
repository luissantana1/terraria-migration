//! Plan 69, 7d7 Q1 (item 974): the three sprite blend modes run on the device and read back against the formulas of vanilla's
//! `BlendState`s. Each mode is drawn over a known clear colour (the target), with premultiplied solid sprites (`Sprite::solid`)
//! of several colours and alphas, one cell per (mode, colour); the cells do not overlap, so each pixel is one draw over the clear.
//!
//! The formulas, with p = the sprite's premultiplied colour (p = c * a) and a its alpha, dst the target before the draw:
//! - `Alpha` (`BlendState.AlphaBlend`, One, InvSrcAlpha): out = p + dst * (1 - a); alpha likewise.
//! - `Additive` (One, One): out = p + dst.
//! - `ReverseSubtract` (`Main.DrawProj_LightsBane`'s multiply, `ReverseSubtract`, SourceAlpha, One): out = dst - p * a, alpha
//!   dst.a - a * a.
//!
//! Tolerance: one 8-bit step per channel. The three formulas must differ beyond one step for the chosen colours (so a mode that
//! fell back to another pipeline would fail, not pass).
//!
//! Needs a Vulkan device (`TRS_REQUIRE_GPU=1` makes a missing device a failure). Without it the test is skipped.

use trs_render::{Blend, FrameStatus, Renderer, Scene, Sprite};
use trs_render_vk::{Options, VulkanRenderer};

const CELL: usize = 4;
const H: usize = 6;
const MODES: [Blend; 3] = [Blend::Alpha, Blend::Additive, Blend::ReverseSubtract];
const COLOURS: [[f32; 4]; 3] = [[0.9, 0.4, 0.2, 0.6], [0.1, 0.8, 0.5, 1.0], [0.6, 0.6, 0.9, 0.25]];
/// The clear colour of the target, as bytes (exact in unorm, so the reference needs no rounding of the target).
const DST: [i32; 4] = [200, 100, 50, 255];

fn renderer(width: usize) -> Option<VulkanRenderer> {
    match VulkanRenderer::new_headless(width as u32, H as u32, Options { validation: true, vsync: false }) {
        Ok(r) => Some(r),
        Err(e) => {
            if std::env::var("TRS_REQUIRE_GPU").as_deref() == Ok("1") {
                panic!("no Vulkan device: {e}");
            }
            eprintln!("skipped: no Vulkan device ({e})");
            None
        }
    }
}

/// The cell index of (mode m, colour c).
fn cell(m: usize, c: usize) -> usize {
    m * COLOURS.len() + c
}

/// The reference output (bytes) of one pixel: the draw's blend of `colour` over `DST`.
fn expected(mode: Blend, colour: [f32; 4]) -> [i32; 4] {
    let a = colour[3];
    let p = [colour[0] * a, colour[1] * a, colour[2] * a, a];
    let mut out = [0f32; 4];
    for ch in 0..4 {
        let d = DST[ch] as f32 / 255.0;
        out[ch] = match mode {
            Blend::Alpha => p[ch] + d * (1.0 - a),
            Blend::Additive => p[ch] + d,
            Blend::ReverseSubtract => d - p[ch] * a,
        };
    }
    out.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as i32)
}

fn sprites() -> Vec<Sprite> {
    let mut out = Vec::new();
    for (m, mode) in MODES.iter().enumerate() {
        for (c, colour) in COLOURS.iter().enumerate() {
            let x = (cell(m, c) * CELL) as f32;
            let mut s = Sprite::solid(x, 0.0, CELL as f32, H as f32, *colour);
            s.blend = *mode;
            out.push(s);
        }
    }
    out
}

#[test]
fn blend_modes_match_vanilla_blend_states_on_the_device() {
    let width = MODES.len() * COLOURS.len() * CELL;
    let Some(mut r) = renderer(width) else { return };
    let clear = DST.map(|b| b as f32 / 255.0);
    let list = sprites();
    let scene = Scene { clear_color: clear, sprites: &list, misc: &[], screen: &[] };
    let mut status = FrameStatus::Rendered;
    for _ in 0..2 {
        status = r.render(&scene).unwrap();
    }
    assert_eq!(status, FrameStatus::Rendered);
    let px = r.read_pixels().unwrap().expect("headless target");
    let s = r.stats();
    assert_eq!((s.validation_errors, s.validation_warnings), (0, 0), "validation layer messages");

    let (mut pixels, mut worst) = (0usize, 0i32);
    for (m, mode) in MODES.iter().enumerate() {
        for (c, colour) in COLOURS.iter().enumerate() {
            let want = expected(*mode, *colour);
            for y in 0..H {
                for x in 0..CELL {
                    let i = (y * width + cell(m, c) * CELL + x) * 4;
                    let got = [px[i] as i32, px[i + 1] as i32, px[i + 2] as i32, px[i + 3] as i32];
                    pixels += 1;
                    let d = (0..4).map(|ch| (want[ch] - got[ch]).abs()).max().unwrap();
                    worst = worst.max(d);
                    assert!(d <= 1, "mode {mode:?} colour {c} pixel ({x},{y}): want {want:?} got {got:?}");
                }
            }
        }
    }
    // The three formulas differ beyond one step for each colour: a fallback to another pipeline would show.
    for colour in COLOURS {
        let a = expected(Blend::Alpha, colour);
        let b = expected(Blend::Additive, colour);
        let c = expected(Blend::ReverseSubtract, colour);
        let far = |x: [i32; 4], y: [i32; 4]| (0..4).any(|ch| (x[ch] - y[ch]).abs() > 1);
        assert!(far(a, b) && far(a, c) && far(b, c), "the modes do not separate for {colour:?}");
    }
    eprintln!("blend_gpu: {pixels} pixels, {} modes x {} colours, worst step {worst}", MODES.len(), COLOURS.len());
}
