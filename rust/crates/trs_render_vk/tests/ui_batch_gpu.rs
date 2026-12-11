//! The UI batch on the device (plan 70, 8b1): nine-slice panels against a CPU reference of their sprites, the transform and
//! the blend, glyph runs of the game's font (positions against a CPU reference), and an offscreen scene with a panel, text
//! and a clipped child. Skipped without a Vulkan device; `TRS_REQUIRE_GPU=1` makes that a failure. The font checks need the
//! game's content (`AssetRoot::find`) and are skipped without it.

use trs_assets::{atlas, AssetRoot, Font, Texture};
use trs_render::ui::{Affine2, Glyph, Margins, UiBatch};
use trs_render::{Blend, FrameStatus, Renderer, Scene, Sprite, SpriteSampler, TextureData, TextureId};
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

/// `w` × `h` texture with texel (x, y) = (x*16, y*16, 0, 255), padded by 2 with edge extrusion (as the atlas uploads it).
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

/// The CPU reference of a list of plain (unrotated) sprites with point sampling: the last sprite covering a device pixel
/// centre gives its texel. The texel of a gradient texture is (x*16, y*16). Returns the colour and the winning sprite.
fn reference(sprites: &[Sprite], w: u32, h: u32) -> Vec<(Option<usize>, [u8; 4])> {
    let mut out = vec![(None, [0u8, 0, 0, 255]); (w * h) as usize];
    for (i, s) in sprites.iter().enumerate() {
        let [x0, y0, dw, dh] = s.dst;
        if dw <= 0.0 || dh <= 0.0 || s.src[2] <= 0.0 || s.src[3] <= 0.0 {
            continue;
        }
        for py in 0..h {
            for px in 0..w {
                let (cx, cy) = (px as f32 + 0.5, py as f32 + 0.5);
                if cx < x0 || cx >= x0 + dw || cy < y0 || cy >= y0 + dh {
                    continue;
                }
                let u = s.src[0] + (cx - x0) / dw * s.src[2];
                let v = s.src[1] + (cy - y0) / dh * s.src[3];
                let tx = (u.floor() as i32).clamp(s.src[0] as i32, (s.src[0] + s.src[2]) as i32 - 1);
                let ty = (v.floor() as i32).clamp(s.src[1] as i32, (s.src[1] + s.src[3]) as i32 - 1);
                out[(py * w + px) as usize] = (Some(i), [(tx * 16) as u8, (ty * 16) as u8, 0, 255]);
            }
        }
    }
    out
}

fn readback(r: &mut VulkanRenderer, sprites: &[Sprite], w: u32, h: u32, clear: [f32; 4]) -> Vec<u8> {
    let scene = Scene { clear_color: clear, sprites, misc: &[], screen: &[] };
    assert_eq!(r.render(&scene).unwrap(), FrameStatus::Rendered);
    r.read_pixels().unwrap().expect("headless target")
}

fn pixel(px: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

#[test]
fn nine_slice_panels_match_the_cpu_reference_on_the_device() {
    let (w, h) = (96u32, 96u32);
    let Some(mut r) = renderer(w, h) else { return };
    // (texture w, texture h, panel, margins, matrix, exact). An exact case is at 1:1 with whole-pixel geometry; the others
    // have a non-integer scale or position, where only the pixels on a piece's edge may differ from the reference.
    let m4 = Margins { left: 4, right: 4, top: 4, bottom: 4 };
    let cases: [(u32, u32, [i32; 4], Margins, Option<Affine2>, bool); 9] = [
        (16, 16, [10, 10, 40, 30], m4, None, true),
        (16, 16, [0, 0, 8, 8], m4, None, true),
        (16, 16, [2, 3, 5, 5], m4, None, true),
        (16, 16, [0, 0, 1, 1], m4, None, true),
        (20, 18, [1, 1, 33, 27], Margins { left: 3, right: 2, top: 2, bottom: 6 }, None, true),
        (16, 16, [0, 0, 41, 29], m4, Some(Affine2 { tx: 3.25, ty: 2.5, ..Affine2::scale(1.5) }), false),
        (8, 8, [0, 0, 30, 12], m4, None, true),
        (16, 12, [3, 4, 30, 20], Margins { left: 0, right: 0, top: 0, bottom: 0 }, None, true),
        (16, 16, [0, 0, 200, 100], m4, Some(Affine2::scale(0.75)), false),
    ];
    for (n, (tw, th, panel, margins, matrix, exact)) in cases.into_iter().enumerate() {
        let tex = r.add_texture(gradient(tw, th)).unwrap();
        ready(&mut r, tex);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Point, matrix).unwrap();
        batch.nine_slice(tex, [tw, th], panel, margins, [255; 4]).unwrap();
        batch.end().unwrap();
        let sprites = batch.sprites().to_vec();
        let px = readback(&mut r, &sprites, w, h, [0.0, 0.0, 0.0, 1.0]);
        let want = reference(&sprites, w, h);
        let mut bad = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let got = pixel(&px, w, x, y);
                let (_, expect) = want[(y * w + x) as usize];
                if got == expect {
                    continue;
                }
                // Only an edge pixel may differ, and only for a non-exact case: the device's rasteriser and the reference
                // round the same edge differently by a pixel.
                let edge = {
                    let me = want[(y * w + x) as usize].0;
                    let mut e = false;
                    for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                                continue;
                            }
                            e |= want[(ny as u32 * w + nx as u32) as usize].0 != me;
                        }
                    }
                    e
                };
                if !(edge && !exact) {
                    bad.push((x, y, got, expect));
                }
            }
        }
        assert!(bad.is_empty(), "case {n}: {} pixels differ, first {:?}", bad.len(), bad.first());
    }
    assert_clean(&r);
}

#[test]
fn transform_and_blend_reach_the_device() {
    let (w, h) = (32u32, 32u32);
    let Some(mut r) = renderer(w, h) else { return };
    // A 4 × 4 red quad at (1, 1), scaled by 2 and moved by (5, 5): device pixels 7..15.
    let mut batch = UiBatch::new();
    batch.begin(Blend::Alpha, SpriteSampler::Point, Some(Affine2 { tx: 5.0, ty: 5.0, ..Affine2::scale(2.0) })).unwrap();
    batch.draw_rect(TextureId::WHITE, [1, 1], None, [1, 1, 4, 4], [255, 0, 0, 255]).unwrap();
    batch.end().unwrap();
    // Additive green (128) over the red at device pixels 10..11: (255, 128, 0) there.
    batch.begin(Blend::Additive, SpriteSampler::Point, None).unwrap();
    batch.draw_rect(TextureId::WHITE, [1, 1], None, [10, 10, 2, 2], [0, 128, 0, 255]).unwrap();
    batch.end().unwrap();
    let sprites = batch.sprites().to_vec();
    let px = readback(&mut r, &sprites, w, h, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(pixel(&px, w, 6, 6), [0, 0, 0, 255], "just outside the scaled quad");
    assert_eq!(pixel(&px, w, 7, 7), [255, 0, 0, 255], "the scaled quad's first pixel");
    assert_eq!(pixel(&px, w, 14, 14), [255, 0, 0, 255], "its last pixel");
    assert_eq!(pixel(&px, w, 15, 15), [0, 0, 0, 255], "just past it");
    let overlap = pixel(&px, w, 10, 10);
    assert_eq!((overlap[0], overlap[1]), (255, 128), "additive over red: {overlap:?}");
    assert_clean(&r);
}

#[test]
fn clip_and_linear_sampler_inside_a_batch() {
    let (w, h) = (32u32, 32u32);
    let Some(mut r) = renderer(w, h) else { return };
    let tex = r.add_texture(gradient(8, 8)).unwrap();
    ready(&mut r, tex);
    let mut batch = UiBatch::new();
    batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    batch.push_clip(4, 4, 10, 10).unwrap();
    batch.draw_rect(TextureId::WHITE, [1, 1], None, [0, 0, 32, 32], [0, 0, 255, 255]).unwrap();
    batch.pop_clip().unwrap();
    batch.end().unwrap();
    // The same texture, linear, 2x: texel-space x of device pixel 20 is 10.25, so the linear value sits between texels.
    batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
    batch.draw(tex, [8, 8], None, trs_render::ui::Dst::Rect([16, 16, 16, 16]), [255; 4], 0.0, [0.0; 2], [1.0; 2], 0, 0.0).unwrap();
    batch.end().unwrap();
    let sprites = batch.sprites().to_vec();
    assert_eq!(sprites[0].clip, Some([4.0, 4.0, 10.0, 10.0]));
    assert_eq!(sprites[1].sampler, SpriteSampler::Linear);
    let px = readback(&mut r, &sprites, w, h, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(pixel(&px, w, 3, 3), [0, 0, 0, 255], "outside the clip");
    assert_eq!(pixel(&px, w, 4, 4), [0, 0, 255, 255], "inside the clip");
    assert_eq!(pixel(&px, w, 13, 13), [0, 0, 255, 255], "the clip's last pixel");
    assert_eq!(pixel(&px, w, 14, 14), [0, 0, 0, 255], "past the clip");
    // Device pixel 20 (centre 20.5) is texel-space u = (20.5 - 16) / 16 * 8 = 2.25 in the 8-texel texture. Linear mixes the
    // texel centres 1.5 (red 16) and 2.5 (red 32) at 0.75: red 28. Point would take texel 2: red 32.
    let got = pixel(&px, w, 20, 20);
    let want_r = 16.0 * (2.25 - 0.5);
    assert!((got[0] as f32 - want_r).abs() <= 2.0, "linear red at 20: {got:?}, want {want_r}");
    assert_clean(&r);
}

/// Glyph runs of the game's font: each glyph's device position equals the reference `pos + R(rot)·(scale·(glyph − origin))`
/// with the glyph's layout position, and the batch's one text call lists the run.
#[test]
fn glyph_runs_place_each_glyph_where_spritefont_would() {
    let Ok(root) = AssetRoot::find() else {
        eprintln!("skipped: no game content for the font");
        return;
    };
    let font = Font::from_xnb(&root.read("Fonts/Mouse_Text").unwrap()).unwrap();
    let text = "Terraria: glyph runs, 1 px and fractional.";
    let mut placed = Vec::new();
    font.layout(text, &mut placed);
    let glyphs: Vec<Glyph> = placed.iter().map(|p| Glyph { page: p.page, src: p.src, x: p.x, y: p.y }).collect();
    let mut batch = UiBatch::new();
    batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    let pos = [16.5f32, 20.25f32];
    let (rot, origin, scale) = (0.3f32, [3.0f32, 1.0f32], [2.0f32, 1.5f32]);
    // The pages are only ids here: the positions do not depend on the textures.
    let pages: Vec<TextureId> = (0..font.pages.len() as u32).map(|i| TextureId(100 + i)).collect();
    batch.text("Mouse_Text", text, &glyphs, &pages, pos, [255; 4], rot, origin, scale, 0, 0.0).unwrap();
    batch.end().unwrap();
    let (s, calls) = (batch.sprites(), batch.calls());
    assert_eq!(calls.len(), 1, "one text call");
    let (sin, cos) = rot.sin_cos();
    let drawn: Vec<&Glyph> = glyphs.iter().filter(|g| g.src[2] > 0 && g.src[3] > 0).collect();
    assert_eq!(s.len(), drawn.len(), "one sprite per glyph with an area");
    for (sprite, g) in s.iter().zip(drawn) {
        let (ox, oy) = ((g.x - origin[0]) * scale[0], (g.y - origin[1]) * scale[1]);
        let want = [pos[0] + cos * ox - sin * oy, pos[1] + sin * ox + cos * oy];
        assert!((sprite.dst[0] - want[0]).abs() < 1e-3 && (sprite.dst[1] - want[1]).abs() < 1e-3, "glyph at {:?}, want {want:?}", sprite.dst);
        assert_eq!(sprite.src, [g.src[0] as f32, g.src[1] as f32, g.src[2] as f32, g.src[3] as f32]);
        assert!((sprite.dst[2] - g.src[2] as f32 * scale[0]).abs() < 1e-4 && (sprite.dst[3] - g.src[3] as f32 * scale[1]).abs() < 1e-4);
    }
}

/// An offscreen scene: a nine-slice panel with a border, text in the game's font, and a child clipped inside the panel.
#[test]
fn offscreen_scene_panel_text_and_clipped_child() {
    let (w, h) = (128u32, 64u32);
    let Some(mut r) = renderer(w, h) else { return };
    let panel_tex = r.add_texture(gradient(16, 16)).unwrap();
    ready(&mut r, panel_tex);
    let font = AssetRoot::find().ok().and_then(|root| Font::from_xnb(&root.read("Fonts/Mouse_Text").ok()?).ok());
    let mut pages = Vec::new();
    let mut glyphs = Vec::new();
    if let Some(f) = &font {
        let mut placed = Vec::new();
        f.layout("Terraria", &mut placed);
        glyphs = placed.iter().map(|p| Glyph { page: p.page, src: p.src, x: p.x, y: p.y }).collect();
        for page in &f.pages {
            let padded: Texture = atlas::extrude(page, atlas::PAD);
            let data = TextureData { width: padded.width, height: padded.height, pad: atlas::PAD, rgba: padded.rgba };
            let id = r.add_texture(data).unwrap();
            pages.push(id);
        }
        // Wait for the font pages too.
        let scene = Scene { clear_color: [0.0; 4], sprites: &[], misc: &[], screen: &[] };
        for _ in 0..200 {
            r.render(&scene).unwrap();
            if pages.iter().all(|&p| r.texture_ready(p)) {
                break;
            }
        }
    }
    let mut batch = UiBatch::new();
    batch.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    // The panel: 16x16 gradient, margins 4, 88 × 40 at (4, 4).
    batch.nine_slice(panel_tex, [16, 16], [4, 4, 88, 40], Margins { left: 4, right: 4, top: 4, bottom: 4 }, [255; 4]).unwrap();
    if let (Some(f), true) = (&font, !pages.is_empty()) {
        // Yellow text (premultiplied in the sprite), 1 px in from the panel's inner corner.
        batch.text("Mouse_Text", "Terraria", &glyphs, &pages, [12.0, 12.0], [255, 255, 0, 255], 0.0, [0.0; 2], [1.0; 2], 0, 0.0).unwrap();
        let _ = f;
    }
    // A child clipped inside the panel: a red 88 × 20 bar at (4, 24), cut to the rectangle (8, 30, 40, 10).
    batch.push_clip(8, 30, 40, 10).unwrap();
    batch.draw_rect(TextureId::WHITE, [1, 1], None, [4, 24, 88, 20], [255, 0, 0, 255]).unwrap();
    batch.pop_clip().unwrap();
    batch.end().unwrap();
    let sprites = batch.sprites().to_vec();
    let px = readback(&mut r, &sprites, w, h, [0.1, 0.1, 0.15, 1.0]);
    // The panel's corner is the texel (0, 0) of the gradient: black.
    assert_eq!(pixel(&px, w, 4, 4), [0, 0, 0, 255], "the panel's corner texel");
    // Inside the child's clip: red. Above it (y 26 is in the bar but outside the clip) and past its right edge: the panel.
    assert_eq!(pixel(&px, w, 20, 35), [255, 0, 0, 255], "inside the clipped child");
    assert_ne!(pixel(&px, w, 20, 27)[0], 255, "above the clip is not red");
    assert_ne!(pixel(&px, w, 60, 35)[0], 255, "past the clip's right edge is not red");
    // Outside the panel: the background.
    let bg = pixel(&px, w, 120, 60);
    assert!((bg[0] as i32 - 26).abs() <= 1 && (bg[2] as i32 - 38).abs() <= 1 && bg[3] == 255, "outside the panel: {bg:?}");
    if font.is_some() {
        let yellow = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| x >= 12 && x < 80 && y >= 12 && y < 26)
            .filter(|&(x, y)| {
                let p = pixel(&px, w, x, y);
                p[0] > 200 && p[1] > 200 && p[2] < 120
            })
            .count();
        assert!(yellow > 40, "text drawn in the game's font: {yellow} yellow pixels");
    }
    assert_clean(&r);
}
