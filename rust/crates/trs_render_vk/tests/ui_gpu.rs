//! The 2D sprite layer's device state (plan 70, 8b1): the per-sprite scissor (`Sprite::clip`) and the sampler
//! (`Sprite::sampler`), read back pixel by pixel with the validation layer on. Skipped without a Vulkan device;
//! `TRS_REQUIRE_GPU=1` makes that a failure.

use trs_render::{FrameStatus, Renderer, Scene, Sprite, SpriteSampler, TextureData, TextureId};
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

/// `w` × `h` texture, padded by 2 with edge extrusion, where texel (x, y) is (x*16, y*16, 0, 255).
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

fn ready(r: &mut VulkanRenderer, tex: TextureId) {
    let scene = Scene { clear_color: [0.0; 4], sprites: &[], misc: &[], screen: &[] };
    for _ in 0..64 {
        r.render(&scene).unwrap();
        if r.texture_ready(tex) {
            return;
        }
    }
    panic!("texture never became ready");
}

fn assert_clean(r: &VulkanRenderer) {
    if r.validation_on() {
        let s = r.stats();
        assert_eq!((s.validation_errors, s.validation_warnings), (0, 0), "validation messages");
    }
}

#[test]
fn scissor_clips_each_sprite_to_its_outward_rounded_rectangle() {
    let (w, h) = (32, 24);
    let Some(mut r) = renderer(w, h) else { return };
    // A full-target red quad clipped to (2.5, 3.2) + (10.1, 5.0): outward, that is x 2..13 and y 3..9.
    let mut clipped = Sprite::solid(0.0, 0.0, w as f32, h as f32, [1.0, 0.0, 0.0, 1.0]);
    clipped.clip = Some([2.5, 3.2, 10.1, 5.0]);
    // A plain green sprite after it is not clipped: it covers the rest of its own rectangle.
    let free = Sprite::solid(20.0, 16.0, 6.0, 6.0, [0.0, 1.0, 0.0, 1.0]);
    // A clip with no area draws nothing.
    let mut empty = Sprite::solid(0.0, 20.0, 32.0, 4.0, [0.0, 0.0, 1.0, 1.0]);
    empty.clip = Some([0.0, 20.0, 0.0, 4.0]);
    // A clip that starts off the target is clamped to it; its right edge (x = 30) cuts the yellow quad.
    let mut off = Sprite::solid(28.0, 0.0, 4.0, 2.0, [1.0, 1.0, 0.0, 1.0]);
    off.clip = Some([-10.0, -10.0, 40.0, 40.0]);
    let sprites = [clipped, free, empty, off];
    let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] };
    assert_eq!(r.render(&scene).unwrap(), FrameStatus::Rendered);
    let px = r.read_pixels().unwrap().expect("headless target");
    for y in 0..h {
        for x in 0..w {
            let got = pixel(&px, w, x, y);
            let inside = (2..13).contains(&x) && (3..9).contains(&y);
            let green = (20..26).contains(&x) && (16..22).contains(&y);
            let want = if green {
                [0, 255, 0, 255]
            } else if inside {
                [255, 0, 0, 255]
            } else if (28..30).contains(&x) && y < 2 {
                [255, 255, 0, 255]
            } else {
                [0, 0, 0, 255]
            };
            assert_eq!(got, want, "pixel ({x}, {y})");
        }
    }
    assert_clean(&r);
}

#[test]
fn clip_changes_split_runs_without_changing_their_order() {
    let (w, h) = (16, 16);
    let Some(mut r) = renderer(w, h) else { return };
    // Alternate clipped and unclipped sprites of one texture: each change makes a run, and the later one wins where they
    // overlap, as the sprite order says.
    let mut sprites = Vec::new();
    for i in 0..6 {
        let mut s = Sprite::solid(0.0, 0.0, 16.0, 16.0, [i as f32 / 5.0, 0.0, 0.0, 1.0]);
        s.clip = if i % 2 == 0 { Some([0.0, 0.0, 8.0, 16.0]) } else { None };
        sprites.push(s);
    }
    let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] };
    r.render(&scene).unwrap();
    let px = r.read_pixels().unwrap().expect("headless target");
    // The last sprite (unclipped, red 1.0) covers everything.
    assert_eq!(pixel(&px, w, 3, 3), [255, 0, 0, 255]);
    assert_eq!(pixel(&px, w, 12, 3), [255, 0, 0, 255]);
    assert_clean(&r);
}

#[test]
fn linear_clamp_interpolates_where_point_clamp_takes_the_texel() {
    let (w, h) = (16, 16);
    let Some(mut r) = renderer(w, h) else { return };
    let tex = r.add_texture(gradient(8, 8)).unwrap();
    ready(&mut r, tex);
    // The texture 2x: texel-space x of device pixel p is (p + 0.5) / 2. For p = 1 that is 0.75: point takes texel 0 (red 0),
    // linear mixes texels 0 and 1 at a quarter (red 16 * 0.25 = 4).
    let mut point = Sprite::plain(tex, [0.0, 0.0, 8.0, 8.0], [0.0, 0.0, 16.0, 16.0], [1.0; 4]);
    point.sampler = SpriteSampler::Point;
    let mut linear = Sprite::plain(tex, [0.0, 0.0, 8.0, 8.0], [0.0, 0.0, 16.0, 16.0], [1.0; 4]);
    linear.sampler = SpriteSampler::Linear;
    for (name, s, want_red) in [("point", point, 0i32), ("linear", linear, 4)] {
        let sprites = [s];
        let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] };
        r.render(&scene).unwrap();
        let px = r.read_pixels().unwrap().expect("headless target");
        let red = pixel(&px, w, 1, 0)[0] as i32;
        assert!((red - want_red).abs() <= 1, "{name}: red {red}, want {want_red}");
    }
    assert_clean(&r);
}

#[test]
fn linear_clamp_at_one_to_one_is_the_point_sampler() {
    let (w, h) = (8, 8);
    let Some(mut r) = renderer(w, h) else { return };
    let tex = r.add_texture(gradient(8, 8)).unwrap();
    ready(&mut r, tex);
    // At 1:1 the texel centres sit on the pixel centres, so both samplers return the texel exactly. The runs also change
    // sampler between sprites, so the pipeline switch is exercised.
    let mut point = Sprite::plain(tex, [0.0, 0.0, 8.0, 8.0], [0.0, 0.0, 8.0, 8.0], [1.0; 4]);
    point.sampler = SpriteSampler::Point;
    let mut linear = Sprite::plain(tex, [0.0, 0.0, 8.0, 8.0], [0.0, 0.0, 8.0, 8.0], [1.0; 4]);
    linear.sampler = SpriteSampler::Linear;
    let mut out = Vec::new();
    for sprites in [vec![point], vec![linear], vec![point, linear]] {
        let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] };
        r.render(&scene).unwrap();
        out.push(r.read_pixels().unwrap().expect("headless target"));
    }
    for y in 0..h {
        for x in 0..w {
            let want = [(x * 16) as u8, (y * 16) as u8, 0, 255];
            assert_eq!(pixel(&out[0], w, x, y), want, "point ({x}, {y})");
            assert_eq!(pixel(&out[1], w, x, y), want, "linear ({x}, {y})");
            assert_eq!(pixel(&out[2], w, x, y), want, "mixed ({x}, {y})");
        }
    }
    assert_clean(&r);
}

/// `w` × `h` texture with alternate texel columns black and white (texel x odd is 255), padded by 2 with edge extrusion.
fn stripes(w: u32, h: u32) -> TextureData {
    let pad = 2;
    let (pw, ph) = (w + 2 * pad, h + 2 * pad);
    let mut rgba = Vec::new();
    for _ in 0..ph {
        for px in 0..pw {
            let x = px.saturating_sub(pad).min(w - 1);
            let v = if x % 2 == 1 { 255 } else { 0 };
            rgba.extend_from_slice(&[v, v, v, 255]);
        }
    }
    TextureData { width: pw, height: ph, pad, rgba }
}

#[test]
fn anisotropic_clamp_at_one_to_one_is_the_point_sampler() {
    let (w, h) = (8, 8);
    let Some(mut r) = renderer(w, h) else { return };
    let tex = r.add_texture(gradient(8, 8)).unwrap();
    ready(&mut r, tex);
    // As the linear test: at 1:1 the footprint is one texel, so anisotropic filtering takes one tap and returns the texel.
    let mut aniso = Sprite::plain(tex, [0.0, 0.0, 8.0, 8.0], [0.0, 0.0, 8.0, 8.0], [1.0; 4]);
    aniso.sampler = SpriteSampler::Anisotropic;
    let mut point = Sprite::plain(tex, [0.0, 0.0, 8.0, 8.0], [0.0, 0.0, 8.0, 8.0], [1.0; 4]);
    point.sampler = SpriteSampler::Point;
    let mut out = Vec::new();
    for sprites in [vec![aniso], vec![point, aniso]] {
        let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] };
        r.render(&scene).unwrap();
        out.push(r.read_pixels().unwrap().expect("headless target"));
    }
    for y in 0..h {
        for x in 0..w {
            let want = [(x * 16) as u8, (y * 16) as u8, 0, 255];
            assert_eq!(pixel(&out[0], w, x, y), want, "anisotropic ({x}, {y})");
            assert_eq!(pixel(&out[1], w, x, y), want, "mixed ({x}, {y})");
        }
    }
    assert_clean(&r);
}

#[test]
fn anisotropic_clamp_on_an_anisotropic_minification_differs_from_linear() {
    // A 24x4 stripe texture drawn at 8x4: the footprint is 3 texels wide and 1 high. Linear takes one bilinear tap per
    // pixel; anisotropic filtering takes 3 taps along the long axis. Pixel p centres sit on texel centres, so linear returns
    // the texel (0 or 255) and anisotropic returns the average of three neighbouring stripes (85 or 170).
    let (w, h) = (8, 4);
    let Some(mut r) = renderer(w, h) else { return };
    let tex = r.add_texture(stripes(24, 4)).unwrap();
    ready(&mut r, tex);
    let mut lin = Sprite::plain(tex, [0.0, 0.0, 24.0, 4.0], [0.0, 0.0, 8.0, 4.0], [1.0; 4]);
    lin.sampler = SpriteSampler::Linear;
    let mut aniso = Sprite::plain(tex, [0.0, 0.0, 24.0, 4.0], [0.0, 0.0, 8.0, 4.0], [1.0; 4]);
    aniso.sampler = SpriteSampler::Anisotropic;
    let mut rows = Vec::new();
    for s in [lin, aniso] {
        let sprites = [s];
        let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] };
        r.render(&scene).unwrap();
        let px = r.read_pixels().unwrap().expect("headless target");
        rows.push((0..w).map(|x| pixel(&px, w, x, 1)[0]).collect::<Vec<u8>>());
    }
    eprintln!("linear reds (row 1): {:?}", rows[0]);
    eprintln!("anisotropic reds (row 1): {:?}", rows[1]);
    if r.anisotropic_filtering() {
        assert_ne!(rows[0], rows[1], "anisotropic filtering should differ from linear on a 3:1 minification");
    } else {
        // No samplerAnisotropy on this device: the sampler falls back to linear, so the two are equal.
        assert_eq!(rows[0], rows[1], "without anisotropy the sampler is linear");
    }
    assert_clean(&r);
}
