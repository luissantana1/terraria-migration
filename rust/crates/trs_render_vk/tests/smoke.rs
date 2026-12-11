//! Headless frames read back pixel by pixel, with the validation layer on (plans/65-window-and-vulkan.md,
//! plans/66-assets.md). Skipped when the machine has no Vulkan device; `TRS_REQUIRE_GPU=1` makes that a failure.

use trs_render::{FrameStatus, Renderer, Scene, Sprite, TextureData, TextureId};
use trs_render_vk::{Options, VulkanRenderer};

fn renderer(w: u32, h: u32) -> Option<VulkanRenderer> {
    match VulkanRenderer::new_headless(w, h, Options { validation: true, vsync: false }) {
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

fn pixel(px: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

fn assert_clean(r: &VulkanRenderer) {
    let s = r.stats();
    if r.validation_on() {
        assert_eq!((s.validation_errors, s.validation_warnings), (0, 0), "validation messages");
    } else {
        eprintln!("validation layer not installed; frame checked without it");
    }
}

/// `w` × `h` texture, padded by 2 with edge extrusion, where pixel (x, y) is (x*16, y*16, 0, 255).
fn gradient(w: u32, h: u32) -> TextureData {
    let pad = 2;
    let (pw, ph) = (w + 2 * pad, h + 2 * pad);
    let mut rgba = Vec::new();
    for py in 0..ph {
        for px in 0..pw {
            let x = px.saturating_sub(pad).min(w - 1);
            let y = py.saturating_sub(pad).min(h - 1);
            rgba.extend_from_slice(&[(x * 16) as u8, (y * 16) as u8, 0, 255]);
        }
    }
    TextureData { width: pw, height: ph, pad, rgba }
}

#[test]
fn solid_sprites_and_blending() {
    let (w, h) = (64, 48);
    let Some(mut r) = renderer(w, h) else { return };
    let sprites = [
        Sprite::solid(8.0, 8.0, 16.0, 16.0, [1.0, 0.0, 0.0, 1.0]),
        // Overlaps the first: drawn on top.
        Sprite::solid(16.0, 16.0, 16.0, 16.0, [0.0, 1.0, 0.0, 1.0]),
        // Half-transparent blue over the clear colour.
        Sprite::solid(40.0, 0.0, 24.0, 48.0, [0.0, 0.0, 1.0, 0.5]),
    ];
    let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] };
    // Several frames, so both frames in flight are used and reused.
    for _ in 0..4 {
        assert_eq!(r.render(&scene).unwrap(), FrameStatus::Rendered);
    }
    let px = r.read_pixels().unwrap().expect("headless target");
    assert_eq!(px.len(), (w * h * 4) as usize);
    assert_eq!(pixel(&px, w, 0, 0), [0, 0, 0, 255], "clear colour");
    assert_eq!(pixel(&px, w, 10, 10), [255, 0, 0, 255], "first rectangle");
    assert_eq!(pixel(&px, w, 20, 20), [0, 255, 0, 255], "second rectangle on top");
    assert_eq!(pixel(&px, w, 31, 31), [0, 255, 0, 255], "second rectangle's last pixel");
    assert_eq!(pixel(&px, w, 32, 32), [0, 0, 0, 255], "just outside");
    let blue = pixel(&px, w, 50, 20);
    assert_eq!(&blue[..2], &[0, 0]);
    assert!((127..=128).contains(&blue[2]), "half-transparent blue: {blue:?}");
    let s = r.stats();
    assert_eq!(s.frames, 4);
    assert_eq!((s.width, s.height), (w, h));
    assert_eq!(s.textures, 1, "only the white texel");
    assert_clean(&r);
}

#[test]
fn textured_sprites_sample_the_right_texels() {
    let (w, h) = (64, 64);
    let Some(mut r) = renderer(w, h) else { return };
    let tex = r.add_texture(gradient(8, 8)).unwrap();
    assert_eq!(r.texture_size(tex), Some((8, 8)));
    let sprites = [
        // The whole texture at 1:1.
        Sprite::image(tex, 0.0, 0.0, 8.0, 8.0),
        // Texel (2, 3) scaled to 8×8, tinted half.
        Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners: None, texture: tex, src: [2.0, 3.0, 1.0, 1.0], dst: [16.0, 0.0, 8.0, 8.0], color: [0.5; 4], shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point },
        // Texels (4..8, 0..4) scaled ×4.
        Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners: None, texture: tex, src: [4.0, 0.0, 4.0, 4.0], dst: [32.0, 0.0, 16.0, 16.0], color: [1.0; 4], shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point },
        // An unknown texture is skipped, not drawn.
        Sprite::image(TextureId(999), 0.0, 32.0, 8.0, 8.0),
    ];
    let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] };
    r.render(&scene).unwrap();
    assert!(r.texture_ready(tex));
    let px = r.read_pixels().unwrap().unwrap();
    for (x, y) in [(0, 0), (7, 0), (0, 7), (5, 6)] {
        assert_eq!(pixel(&px, w, x, y), [(x * 16) as u8, (y * 16) as u8, 0, 255], "1:1 at ({x}, {y})");
    }
    assert_eq!(pixel(&px, w, 8, 0), [0, 0, 0, 255], "nothing beyond the texture");
    for (x, y) in [(16, 0), (23, 7)] {
        // Half the texel over opaque black: colour halves, alpha stays 1 (0.5 + (1 - 0.5) × 1).
        assert_eq!(pixel(&px, w, x, y), [16, 24, 0, 255], "tinted texel at ({x}, {y})");
    }
    // Destination pixel (32 + 4i, 4j) shows texel (4 + i, j).
    for (i, j) in [(0u32, 0u32), (3, 3), (1, 2)] {
        assert_eq!(pixel(&px, w, 32 + 4 * i + 1, 4 * j + 2), [((4 + i) * 16) as u8, (j * 16) as u8, 0, 255]);
    }
    assert_eq!(pixel(&px, w, 2, 34), [0, 0, 0, 255], "unknown texture not drawn");
    assert!(r.stats().sprites_waiting >= 1);
    assert_clean(&r);
}

#[test]
fn large_texture_uploads_over_several_frames() {
    let Some(mut r) = renderer(16, 16) else { return };
    // 1500×1500 + padding = 9 MB: more than two frames' budget.
    let tex = r.add_texture(gradient(1500, 1500)).unwrap();
    let scene = Scene { clear_color: [0.0; 4], sprites: &[Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners: None, texture: tex, src: [10.0, 10.0, 1.0, 1.0], dst: [0.0, 0.0, 16.0, 16.0], color: [1.0; 4], shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point }], misc: &[], screen: &[] };
    let mut frames = 0;
    while !r.texture_ready(tex) {
        r.render(&scene).unwrap();
        frames += 1;
        assert!(frames < 10);
    }
    assert!(frames >= 3, "uploaded in {frames} frames");
    let s = r.stats();
    assert!(s.max_frame_upload <= trs_render_vk::UPLOAD_BUDGET, "{} bytes in one frame", s.max_frame_upload);
    assert!(s.sprites_waiting >= 2, "drawn only once ready");
    r.render(&scene).unwrap();
    let px = r.read_pixels().unwrap().unwrap();
    assert_eq!(pixel(&px, 16, 8, 8), [160, 160, 0, 255]);
    assert_clean(&r);
}

#[test]
fn atlas_grows_by_layers() {
    let Some(mut r) = renderer(8, 8) else { return };
    // Two 3000×3000 textures cannot share a 4096² page.
    let a = r.add_texture(gradient(3000, 3000)).unwrap();
    let b = r.add_texture(gradient(3000, 3000)).unwrap();
    assert_eq!(r.stats().atlas_pages, 2);
    let sprites = [
        Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners: None, texture: a, src: [1.0, 2.0, 1.0, 1.0], dst: [0.0, 0.0, 4.0, 8.0], color: [1.0; 4], shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point },
        Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners: None, texture: b, src: [3.0, 1.0, 1.0, 1.0], dst: [4.0, 0.0, 4.0, 8.0], color: [1.0; 4], shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point },
    ];
    let scene = Scene { clear_color: [0.0; 4], sprites: &sprites, misc: &[], screen: &[] };
    while !(r.texture_ready(a) && r.texture_ready(b)) {
        r.render(&scene).unwrap();
    }
    r.render(&scene).unwrap();
    let px = r.read_pixels().unwrap().unwrap();
    assert_eq!(pixel(&px, 8, 1, 4), [16, 32, 0, 255], "texture on layer 0");
    assert_eq!(pixel(&px, 8, 6, 4), [48, 16, 0, 255], "texture on layer 1");
    assert_clean(&r);
}

#[test]
fn rejects_bad_texture_data() {
    let Some(mut r) = renderer(8, 8) else { return };
    assert!(r.add_texture(TextureData { width: 4, height: 4, pad: 2, rgba: vec![0; 64] }).is_err(), "no pixels inside the padding");
    assert!(r.add_texture(TextureData { width: 6, height: 6, pad: 2, rgba: vec![0; 10] }).is_err(), "wrong byte count");
    assert!(r.add_texture(gradient(5000, 4)).is_err(), "wider than a page");
}

#[test]
fn empty_scene_and_overflow() {
    let Some(mut r) = renderer(8, 8) else { return };
    let scene = Scene { clear_color: [0.0, 0.5, 1.0, 1.0], sprites: &[], misc: &[], screen: &[] };
    r.render(&scene).unwrap();
    let px = r.read_pixels().unwrap().unwrap();
    let c = pixel(&px, 8, 4, 4);
    assert_eq!(c[0], 0);
    assert!((127..=128).contains(&c[1]));
    assert_eq!(&c[2..], &[255, 255]);

    let many = vec![Sprite::solid(0.0, 0.0, 1.0, 1.0, [1.0; 4]); trs_render_vk::MAX_SPRITES + 5];
    r.render(&Scene { clear_color: [0.0; 4], sprites: &many, misc: &[], screen: &[] }).unwrap();
    assert_eq!(r.stats().sprites_dropped, 5);
    assert_clean(&r);
}

#[test]
fn shaders_pass_spirv_val() {
    let Ok(out) = std::process::Command::new("spirv-val").arg("--version").output() else {
        eprintln!("spirv-val not installed; skipped");
        return;
    };
    assert!(out.status.success());
    let dir = std::env::temp_dir().join(format!("trs-spirv-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in trs_render_vk::shader_binaries() {
        assert_eq!(bytes.len() % 4, 0, "{name}");
        assert_eq!(&bytes[..4], &0x0723_0203u32.to_le_bytes(), "{name}: SPIR-V magic");
        let path = dir.join(format!("{name}.spv"));
        std::fs::write(&path, bytes).unwrap();
        let out = std::process::Command::new("spirv-val").args(["--target-env", "vulkan1.1"]).arg(&path).output().unwrap();
        assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corner_colours_interpolate() {
    let (w, h) = (32, 32);
    let Some(mut r) = renderer(w, h) else { return };
    let red = [1.0, 0.0, 0.0, 1.0];
    let green = [0.0, 1.0, 0.0, 1.0];
    let blue = [0.0, 0.0, 1.0, 1.0];
    let white = [1.0, 1.0, 1.0, 1.0];
    let mut s = Sprite::solid(0.0, 0.0, 32.0, 32.0, [1.0; 4]);
    s.corners = Some([red, green, blue, white]);
    let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &[s], misc: &[], screen: &[] };
    r.render(&scene).unwrap();
    let px = r.read_pixels().unwrap().unwrap();
    // Near each corner, that corner's colour dominates.
    let tl = pixel(&px, w, 0, 0);
    let tr = pixel(&px, w, 31, 0);
    let bl = pixel(&px, w, 0, 31);
    let br = pixel(&px, w, 31, 31);
    assert!(tl[0] > 240 && tl[1] < 15 && tl[2] < 15, "{tl:?}");
    assert!(tr[1] > 240 && tr[0] < 15 && tr[2] < 15, "{tr:?}");
    assert!(bl[2] > 240 && bl[0] < 15 && bl[1] < 15, "{bl:?}");
    assert!(br.iter().all(|&c| c > 240), "{br:?}");
    // The middle of the top edge is halfway between red and green.
    let mid = pixel(&px, w, 16, 0);
    assert!((110..=145).contains(&mid[0]) && (110..=145).contains(&mid[1]), "{mid:?}");
    assert_clean(&r);
}

#[test]
fn flips_rotations_and_additive_blending() {
    let (w, h) = (32, 16);
    let Some(mut r) = renderer(w, h) else { return };
    let tex = r.add_texture(gradient(8, 8)).unwrap();
    // The texel (x, y) is (16x, 16y, 0): a flip moves the texel, a rotation moves the quad.
    let flip_x = Sprite { flip_x: true, ..Sprite::image(tex, 0.0, 0.0, 8.0, 8.0) };
    let flip_y = Sprite { flip_y: true, ..Sprite::image(tex, 0.0, 8.0, 8.0, 8.0) };
    // A quarter turn clockwise about the origin (source pixel (0, 0)), which lands on the destination's (16, 0).
    let turned = Sprite { rot: std::f32::consts::FRAC_PI_2, ..Sprite::image(tex, 16.0, 0.0, 8.0, 8.0) };
    let turned = Sprite { dst: [16.0, 0.0, 8.0, 8.0], ..turned };
    // The additive quad: its premultiplied colour (0.25, 0, 0, 0.5) added to the clear colour (0.2, 0.2, 0.2, 1).
    let additive = Sprite { blend: trs_render::Blend::Additive, ..Sprite::solid(24.0, 0.0, 8.0, 8.0, [0.5, 0.0, 0.0, 0.5]) };
    let blended = Sprite::solid(24.0, 8.0, 8.0, 8.0, [0.5, 0.0, 0.0, 0.5]);
    let scene = Scene { clear_color: [0.2, 0.2, 0.2, 1.0], sprites: &[flip_x, flip_y, turned, additive, blended], misc: &[], screen: &[] };
    r.render(&scene).unwrap();
    r.render(&scene).unwrap();
    let px = r.read_pixels().unwrap().unwrap();
    // Mirrored in x: pixel (0, 0) shows texel (7, 0); mirrored in y: pixel (0, 8) shows texel (0, 7).
    assert_eq!(pixel(&px, w, 0, 0), [112, 0, 0, 255], "flip x");
    assert_eq!(pixel(&px, w, 0, 8), [0, 112, 0, 255], "flip y");
    // The quarter turn about (16, 0) covers x 8..16, y 0..8; the pixel (12, 2) centre is texel (2, 3).
    assert_eq!(pixel(&px, w, 12, 2), [32, 48, 0, 255], "quarter turn");
    assert_eq!(pixel(&px, w, 20, 4), [51, 51, 51, 255], "nothing outside the drawn quads");
    // Additive: 0.2 + 0.25 = 0.45 in red, the alpha stays 1 (115, 51, 51). Alpha blending gives red 0.35 (89).
    let near = |got: [u8; 4], want: [u8; 3]| (0..3).all(|c| (got[c] as i32 - want[c] as i32).abs() <= 1) && got[3] == 255;
    assert!(near(pixel(&px, w, 26, 2), [115, 51, 51]), "additive: {:?}", pixel(&px, w, 26, 2));
    assert!(near(pixel(&px, w, 26, 10), [89, 25, 25]), "alpha blend: {:?}", pixel(&px, w, 26, 10));
    assert_clean(&r);
}
