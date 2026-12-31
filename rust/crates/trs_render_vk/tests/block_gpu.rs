//! A block drawn as one sprite (`ShaderId::BLOCK`, `block.vert`) gives the same picture as its nine or four pieces drawn one by one, on the device:
//! at several zooms, at places with a fraction, mirrored, and in the flipped view.
//!
//! Needs a Vulkan device (`TRS_REQUIRE_GPU=1` makes a missing device a failure). Without it the test is skipped.

use trs_render::{block_corners, Blend, Renderer, Scene, ShaderId, Sprite, SpriteSampler, TextureData, TextureId};
use trs_render_vk::{Options, VulkanRenderer};

const SIZE: u32 = 256;

fn sprite(texture: TextureId, src: [f32; 4], dst: [f32; 4], color: [f32; 4], flip_x: bool) -> Sprite {
    Sprite { rot: 0.0, origin: [0.0; 2], flip_x, flip_y: false, blend: Blend::Alpha, corners: None, texture, src, dst, color, shader: ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: SpriteSampler::Point }
}

#[test]
fn a_whole_block_is_its_pieces() {
    let mut r = match VulkanRenderer::new_headless(SIZE, SIZE, Options { validation: true, vsync: false }) {
        Ok(r) => r,
        Err(e) if std::env::var("TRS_REQUIRE_GPU").as_deref() == Ok("1") => panic!("no Vulkan device: {e}"),
        Err(e) => return eprintln!("skipped: no Vulkan device ({e})"),
    };
    let rgba = (0..64 * 64).flat_map(|k: u32| [(k * 37 + 11) as u8, (k * 91 + 53) as u8, (k * 151 + 7) as u8, 255 - (k * 23 % 90) as u8]).collect();
    let tex = r.add_texture(TextureData { width: 64, height: 64, pad: 0, rgba }).unwrap();
    let mut seed = 1u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed >> 16
    };
    for (zoom, shift, flipped_view) in [(1.0, 0.0, false), (1.0, 0.0, true), (2.0, 0.0, false), (1.25, 0.0, false), (1.37, 0.0, false), (1.0, 0.5, false)] {
        r.set_view_flip(flipped_view);
        let (mut whole, mut pieces) = (Vec::new(), Vec::new());
        for k in 0..100 {
            let place = [(k % 10 * 16) as f32 + shift, (k / 10 * 16) as f32];
            let src = [(next() % 48) as f32, (next() % 48) as f32];
            let (four, flip) = (next() % 3 == 0, next() % 4 == 0);
            let colors: [[u8; 3]; 9] = std::array::from_fn(|_| [next() as u8, next() as u8, next() as u8]);
            let dst = [place[0] * zoom, place[1] * zoom, 16.0 * zoom, 16.0 * zoom];
            let mut one = sprite(tex, [src[0], src[1], 16.0, 16.0], dst, [1.0; 4], flip);
            one.shader = ShaderId::BLOCK;
            one.corners = Some(block_corners(&colors, four, place, zoom));
            whole.push(one);
            let cuts: &[[f32; 2]] = if four { &[[0.0, 8.0], [8.0, 8.0]] } else { &[[0.0, 4.0], [4.0, 8.0], [12.0, 4.0]] };
            for (i, [y, h]) in cuts.iter().enumerate() {
                for (j, [x, w]) in cuts.iter().enumerate() {
                    let [red, green, blue] = colors[i * cuts.len() + j].map(|v| v as f32 / 255.0);
                    let dst = [(place[0] + x) * zoom, (place[1] + y) * zoom, w * zoom, h * zoom];
                    pieces.push(sprite(tex, [src[0] + x, src[1] + y, *w, *h], dst, [red, green, blue, 1.0], flip));
                }
            }
        }
        let mut shot = |sprites: &[Sprite]| {
            for _ in 0..2 {
                r.render(&Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites, misc: &[], screen: &[] }).unwrap();
            }
            r.read_pixels().unwrap().expect("headless target")
        };
        let (a, b) = (shot(&whole), shot(&pieces));
        assert!(b.chunks(4).filter(|p| p[..3] != [0, 0, 0]).count() > 20_000, "something is drawn");
        let unlike = a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count();
        assert_eq!(unlike, 0, "zoom {zoom}, shift {shift}, flipped {flipped_view}");
    }
    assert_eq!(r.stats().validation_errors, 0);
}
