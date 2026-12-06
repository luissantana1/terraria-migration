//! The GPU lighting blur against the CPU reference (`trs_world::light::LightMap::blur`), bit for bit, with the
//! validation layer on (plans/68-lighting.md, 6e). Skipped without a Vulkan device unless `TRS_REQUIRE_GPU=1`.

use trs_render::Renderer;
use trs_render_vk::{Options, VulkanRenderer};
use trs_world::light::{FastRandom, LightMap, Mask};

#[test]
fn gpu_blur_equals_the_cpu_reference() {
    let mut r = match VulkanRenderer::new_headless(8, 8, Options { validation: true, vsync: false }) {
        Ok(r) => r,
        Err(e) => {
            assert!(std::env::var("TRS_REQUIRE_GPU").as_deref() != Ok("1"), "no Vulkan device: {e}");
            return;
        }
    };
    for (w, h, seed) in [(144usize, 106usize, 1u64), (37, 23, 7), (200, 150, 99)] {
        let mut cpu = LightMap::new(seed);
        cpu.set_size(w, h);
        cpu.non_visible_padding = 18.min(w / 3).min(h / 3);
        // Random lights over random masks, all five kinds.
        let mut rng = FastRandom::new(seed * 31 + 5);
        for i in 0..w * h {
            let lit = rng.next_max(9) == 0;
            cpu.colors[i] = if lit { [rng.next_float() * 1.2, rng.next_float(), rng.next_float() * 0.8] } else { [0.0; 3] };
            cpu.mask[i] = match rng.next_max(5) {
                0 => Mask::Solid,
                1 => Mask::Water,
                2 => Mask::Honey,
                3 => Mask::CrackedBricks,
                _ => Mask::None,
            };
        }
        let mut gpu = cpu.clone();
        cpu.blur();
        gpu.blur_with(&mut |colors, decay, w, h, pad| r.blur_light(colors, decay, w, h, pad).unwrap());
        let n = w * h;
        let differ = (0..n).filter(|&i| cpu.colors[i].map(f32::to_bits) != gpu.colors[i].map(f32::to_bits)).count();
        assert_eq!(differ, 0, "{w}x{h}: {differ} cells differ");
        assert_eq!(cpu.random, gpu.random, "the jitter stream advances the same");
    }
    let s = r.stats();
    if r.validation_on() {
        assert_eq!((s.validation_errors, s.validation_warnings), (0, 0));
    }
}
