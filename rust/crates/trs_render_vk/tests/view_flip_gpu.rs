//! Plan 69, L3 part E: the view flip (vanilla's `GameViewMatrix.Effects` `FlipVertically` and `Rasterizer` `CullClockwise` while the
//! local player's `gravDir` is not 1, Main.cs 63364-63374).
//!
//! The flip is a renderer state (`VulkanRenderer::set_view_flip`), not a scene field. Checks, on the device:
//! * sprites: the flipped frame is the exact vertical mirror of the unflipped frame (every row `H - 1 - y` of the flipped image equals
//!   row `y` of the unflipped one), and switching the flip back off returns the unflipped frame;
//! * misc draws: the same mirror for a strip pass whose draws are culled `CounterClockwise` (the clockwise triangle kept, the other
//!   culled). The flipped view must keep the same triangle (now counter-clockwise on screen) through the `Clockwise` cull. A wrong
//!   cull would drop it, and the mirror check fails.
//!
//! Needs a Vulkan device (`TRS_REQUIRE_GPU=1` makes a missing device a failure). Without it the tests are skipped.

use trs_present::misc_draw::{matrix_columns, misc_pass_index, misc_registers, MiscParams};
use trs_render::{Blend, MiscCull, MiscDraw, MiscS0, MiscSampler, MiscVertex, Renderer, Scene, ShaderId, Sprite, TextureData};
use trs_render_vk::{Options, VulkanRenderer};

const W: usize = 64;
const H: usize = 48;

fn renderer() -> Option<VulkanRenderer> {
    match VulkanRenderer::new_headless(W as u32, H as u32, Options { validation: true, vsync: false }) {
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

/// A texture with a varied pattern (every texel differs, alpha below 255 in places).
fn pattern(w: usize, h: usize, seed: usize) -> TextureData {
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let k = y * w + x + seed * 97;
            rgba.extend_from_slice(&[((k * 37 + 11) % 256) as u8, ((k * 91 + 53) % 256) as u8, ((k * 151 + 7) % 256) as u8, (255 - (k * 23) % 90) as u8]);
        }
    }
    TextureData { width: w as u32, height: h as u32, pad: 0, rgba }
}

/// The frame as the device reads it back, after two renders (the frame in flight, as the other GPU checks do).
fn frame(r: &mut VulkanRenderer, sprites: &[Sprite], misc: &[MiscDraw<'_>], clear: [f32; 4]) -> Vec<u8> {
    for _ in 0..2 {
        r.render(&Scene { clear_color: clear, sprites, misc, screen: &[] }).unwrap();
    }
    r.read_pixels().unwrap().expect("headless target")
}

/// `flipped` is `plain` mirrored: row `H - 1 - y` of `flipped` equals row `y` of `plain`, exactly.
fn assert_mirror(plain: &[u8], flipped: &[u8], what: &str) {
    assert_eq!(plain.len(), W * H * 4, "{what}: the frame size");
    assert_eq!(flipped.len(), W * H * 4, "{what}: the frame size");
    for y in 0..H {
        let a = &plain[y * W * 4..(y + 1) * W * 4];
        let b = &flipped[(H - 1 - y) * W * 4..(H - y) * W * 4];
        if a != b {
            let x = (0..W * 4).find(|i| a[*i] != b[*i]).unwrap();
            panic!("{what}: row {y} differs from the mirrored row {} at byte {x}", H - 1 - y);
        }
    }
}

#[test]
fn view_flip_mirrors_the_sprites_exactly() {
    let Some(mut r) = renderer() else { return };
    let tex = r.add_texture(pattern(8, 6, 0)).unwrap();
    // Two sprites, the second blended over the first at half alpha; integer destinations, so the mirror lands on pixel edges.
    let sprites = [
        Sprite::plain(tex, [0.0, 0.0, 8.0, 6.0], [5.0, 3.0, 40.0, 30.0], [1.0; 4]),
        Sprite::plain(tex, [0.0, 0.0, 8.0, 6.0], [20.0, 20.0, 30.0, 20.0], [1.0, 1.0, 1.0, 0.5]),
    ];
    let clear = [0.1, 0.2, 0.3, 1.0];
    let plain = frame(&mut r, &sprites, &[], clear);
    r.set_view_flip(true);
    let flipped = frame(&mut r, &sprites, &[], clear);
    assert!(plain != flipped, "the flip changes the frame");
    assert_mirror(&plain, &flipped, "sprites");
    // Off again: the unflipped frame comes back exactly.
    r.set_view_flip(false);
    let back = frame(&mut r, &sprites, &[], clear);
    assert!(plain == back, "switching the flip back off returns the unflipped frame");
}

#[test]
fn view_flip_mirrors_the_misc_draws_and_keeps_the_front_faces() {
    let Some(mut r) = renderer() else { return };
    let white = r.add_misc_image(TextureData { width: 1, height: 1, pad: 0, rgba: vec![255; 4] }).unwrap();
    let image = r.add_misc_image(pattern(16, 12, 1)).unwrap();
    // The LensFlare pass (a sprite-stage vertex stage, as the existing cull check uses).
    let index = misc_pass_index("LensFlare").unwrap();
    let pass = ShaderId::misc(index as u16);
    let registers = misc_registers(index, &MiscParams::default()).unwrap();
    let matrix = matrix_columns(pixel_matrix(W as f32, H as f32, 0.0));
    let quad = |x0: f32, x1: f32| -> [MiscVertex; 4] {
        let v = |x: f32, y: f32| MiscVertex { position: [x, y, 0.0], color: [255, 255, 255, 255], uv: [x / 16.0, y / 12.0, 0.0] };
        [v(x0, 0.0), v(x1, 0.0), v(x0, 12.0), v(x1, 12.0)]
    };
    // Cell 0 (x 0..16): the vertices (0,0), (16,0), (0,12) are clockwise on a y-down screen, and the cell's other half is the
    // reverse order. Cell 1 (x 16..32): the quad's triangle (16,0), (32,0), (16,12) with its indices reversed: counter-clockwise.
    let cw_vertices: &'static [MiscVertex] = Box::leak(Box::new(quad(0.0, 16.0)));
    let cw_indices: &'static [u16] = Box::leak(Box::new([0u16, 1, 2]));
    let ccw_vertices: &'static [MiscVertex] = Box::leak(Box::new(quad(16.0, 32.0)));
    let ccw_indices: &'static [u16] = Box::leak(Box::new([0u16, 2, 1]));
    let mk = |vertices: &'static [MiscVertex], indices: &'static [u16]| MiscDraw {
        pass,
        vertices,
        indices,
        registers,
        matrix,
        s0: MiscS0::Image(image),
        s1: Some(white),
        s2: None,
        sampler: MiscSampler::PointWrap,
        blend: Blend::Alpha,
        cull: MiscCull::CounterClockwise,
        after_sprites: 0,
    };
    let draws = [mk(cw_vertices, cw_indices), mk(ccw_vertices, ccw_indices)];
    let clear = [0.0, 0.0, 0.0, 1.0];
    let plain = frame(&mut r, &[], &draws, clear);
    // The cull as the unflipped view has it: the clockwise triangle is drawn, the counter-clockwise one is not.
    let cell = |img: &[u8], x0: usize, x1: usize| -> u64 { (0..H).flat_map(|y| (x0..x1).map(move |x| (y, x))).map(|(y, x)| img[(y * W + x) * 4..(y * W + x) * 4 + 3].iter().map(|b| *b as u64).sum::<u64>()).sum() };
    assert!(cell(&plain, 0, 16) > 0, "the clockwise triangle is drawn unflipped");
    assert_eq!(cell(&plain, 16, 32), 0, "the counter-clockwise triangle is culled unflipped");
    r.set_view_flip(true);
    let flipped = frame(&mut r, &[], &draws, clear);
    assert_mirror(&plain, &flipped, "misc");
    assert!(cell(&flipped, 0, 16) > 0, "the same triangle is still drawn, mirrored");
}

/// The pixel matrix of the misc checks (`misc_gpu.rs`): pixels to clip space, y down.
fn pixel_matrix(w: f32, h: f32, shift: f32) -> [[f32; 4]; 4] {
    [[2.0 / w, 0.0, 0.0, 0.0], [0.0, -2.0 / h, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [-1.0 + shift, 1.0, 0.0, 1.0]]
}
