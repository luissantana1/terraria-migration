//! A source rectangle that reaches outside its texture: vanilla clamps to the texture's edge. Here textures share a page, and the neighbour must
//! not show (2026-12-30: the forest stood behind characters whose sleeve sheet is narrower than its frames).
//!
//! Needs a Vulkan device (`TRS_REQUIRE_GPU=1` makes a missing device a failure). Without it the test is skipped.

use trs_render::{MiscDraw, Renderer, Scene, Sprite, SpriteSampler, TextureData};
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

/// With the border the game's sheets have (`trs_assets::atlas::PAD`): the edge texels once more, twice.
fn plain(w: u32, h: u32, colour: [u8; 4]) -> TextureData {
    let (w, h) = (w + 4, h + 4);
    TextureData { width: w, height: h, pad: 2, rgba: colour.repeat((w * h) as usize) }
}

/// The frame as the device reads it back, after two renders (the frame in flight, as the other GPU checks do).
fn frame(r: &mut VulkanRenderer, sprites: &[Sprite], misc: &[MiscDraw<'_>], clear: [f32; 4]) -> Vec<u8> {
    for _ in 0..2 {
        r.render(&Scene { clear_color: clear, sprites, misc, screen: &[] }).unwrap();
    }
    r.read_pixels().unwrap().expect("headless target")
}

#[test]
fn outside_its_texture_a_sprite_reads_the_edge() {
    let Some(mut r) = renderer() else { return };
    // Side by side and one under the other on the page, whatever the order the packer takes.
    let red: Vec<_> = (0..4).map(|_| r.add_texture(plain(40, 56, [255, 0, 0, 255])).unwrap()).collect();
    let empty = r.add_texture(plain(40, 56, [0; 4])).unwrap();
    let more: Vec<_> = (0..4).map(|_| r.add_texture(plain(40, 56, [255, 0, 0, 255])).unwrap()).collect();
    let green = r.add_texture(plain(40, 56, [0, 255, 0, 255])).unwrap();
    r.add_texture(plain(40, 56, [255, 0, 0, 255])).unwrap();
    assert_eq!((red.len(), more.len()), (4, 4));
    for sampler in [SpriteSampler::Point, SpriteSampler::Linear, SpriteSampler::Anisotropic] {
        for src in [[40.0, 0.0, 40.0, 56.0], [-40.0, 0.0, 40.0, 56.0], [0.0, 56.0, 40.0, 56.0], [0.0, 0.0, 40.0, 56.0], [20.0, 28.0, 40.0, 56.0]] {
            for (texture, seen) in [(empty, [0, 0, 255, 255]), (green, [0, 255, 0, 255])] {
                let s = Sprite { sampler, ..Sprite::plain(texture, src, [0.0, 0.0, W as f32, H as f32], [1.0; 4]) };
                let f = frame(&mut r, &[s], &[], [0.0, 0.0, 1.0, 1.0]);
                assert!(f.chunks(4).all(|p| p == seen), "{sampler:?} {src:?}: {:?}", f.chunks(4).find(|p| *p != seen));
            }
        }
    }
}
