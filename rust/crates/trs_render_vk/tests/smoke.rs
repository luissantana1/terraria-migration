//! A headless frame read back pixel by pixel, with the validation layer on (plans/65-window-and-vulkan.md).
//! Skipped when the machine has no Vulkan device; `TRS_REQUIRE_GPU=1` makes that a failure.

use trs_render::{FrameStatus, Rect, Renderer, Scene};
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

#[test]
fn headless_frame_matches_the_scene() {
    let (w, h) = (64, 48);
    let Some(mut r) = renderer(w, h) else { return };
    let rects = [
        Rect::new(8.0, 8.0, 16.0, 16.0, [1.0, 0.0, 0.0, 1.0]),
        // Overlaps the first: drawn on top.
        Rect::new(16.0, 16.0, 16.0, 16.0, [0.0, 1.0, 0.0, 1.0]),
        // Half-transparent blue over the clear colour.
        Rect::new(40.0, 0.0, 24.0, 48.0, [0.0, 0.0, 1.0, 0.5]),
    ];
    let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], rects: &rects };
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
    if r.validation_on() {
        assert_eq!((s.validation_errors, s.validation_warnings), (0, 0), "validation messages");
    } else {
        eprintln!("validation layer not installed; frame checked without it");
    }
}

#[test]
fn empty_scene_and_overflow() {
    let Some(mut r) = renderer(8, 8) else { return };
    let scene = Scene { clear_color: [0.0, 0.5, 1.0, 1.0], rects: &[] };
    r.render(&scene).unwrap();
    let px = r.read_pixels().unwrap().unwrap();
    let c = pixel(&px, 8, 4, 4);
    assert_eq!(c[0], 0);
    assert!((127..=128).contains(&c[1]));
    assert_eq!(&c[2..], &[255, 255]);

    let many = vec![Rect::new(0.0, 0.0, 1.0, 1.0, [1.0; 4]); trs_render_vk::MAX_RECTS + 5];
    r.render(&Scene { clear_color: [0.0; 4], rects: &many }).unwrap();
    let s = r.stats();
    assert_eq!(s.rects_dropped, 5);
    if r.validation_on() {
        assert_eq!((s.validation_errors, s.validation_warnings), (0, 0));
    }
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
