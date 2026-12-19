//! Plan 72, 10a.11 follow-up 7c: a deterministic benchmark of the world draw on a real world file (read only): the same camera positions,
//! the same frames, the CPU time of each part of `WorldView::draw` (every texture is a stand-in id, so the sprite list is built in full) and of
//! the lighting. `cargo run --release -p trs_client --example world_bench -- <file.wld> [frames] [width] [height]`
use std::time::Instant;

use trs_client::content::Content;
use trs_client::world_view::WorldView;
use trs_render::{DyeImageId, FrameStats, FrameStatus, MiscImageId, RenderError, Renderer, Scene, TextureData, TextureId};

struct Null;
impl Renderer for Null {
    fn resize(&mut self, _: u32, _: u32) {}
    fn render(&mut self, _: &Scene<'_>) -> Result<FrameStatus, RenderError> {
        Ok(FrameStatus::Skipped)
    }
    fn stats(&self) -> FrameStats {
        unimplemented!()
    }
    fn add_texture(&mut self, _: TextureData) -> Result<TextureId, RenderError> {
        Ok(TextureId(1))
    }
    fn texture_ready(&self, _: TextureId) -> bool {
        true
    }
    fn update_texture(&mut self, _: TextureId, _: TextureData) -> Result<(), RenderError> {
        Ok(())
    }
    fn add_dye_image(&mut self, _: TextureData) -> Result<DyeImageId, RenderError> {
        unimplemented!()
    }
    fn add_misc_image(&mut self, _: TextureData) -> Result<MiscImageId, RenderError> {
        unimplemented!()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: world_bench <file.wld> [frames] [width] [height]");
    let frames: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(120);
    let view = (args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1920u32), args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1080u32));
    let world = trs_world::wld::load(std::path::Path::new(path)).expect("load world");
    let spawn = world.spawn;
    let surface = world.world_surface as i32;
    println!("world {}x{}, spawn {:?}, surface row {surface}, view {}x{}, {frames} frames per spot", world.width, world.height, spawn, view.0, view.1);
    let mut v = WorldView::new(world, 1);
    v.fixed_texture = Some(TextureId(1));
    let mut content = Content::new();
    let r = Null;
    // The map's per-frame costs (the reveal feed, and the piece copies the upload made every frame before the dirty-region change).
    {
        let (w, h) = (v.world.width, v.world.height);
        let mut mc = trs_client::map_client::MapClient::new(w, h);
        v.look_at_tile(spawn.0, spawn.1);
        let mut out = Vec::new();
        v.update_light(view, None);
        v.draw(view, &mut content, &Null, &mut out);
        let mut null = Null;
        mc.store.upload(&mut null).unwrap();
        let t = Instant::now();
        for _ in 0..frames {
            if let Some(l) = v.env.light.as_ref() {
                mc.store.reveal(&v.world, l, spawn, true);
            }
        }
        let reveal = t.elapsed().as_micros() as f64 / frames as f64;
        let t = Instant::now();
        let mut sink = 0usize;
        for _ in 0..frames {
            let (cols, rows) = mc.store.renderer.texture.piece_count();
            for j in 0..rows {
                for i in 0..cols {
                    sink += mc.store.renderer.texture.copy_piece(i, j).len();
                }
            }
        }
        let copies = t.elapsed().as_micros() as f64 / frames as f64;
        mc.store.upload(&mut null).unwrap();
        let t = Instant::now();
        for _ in 0..frames {
            mc.store.upload(&mut null).unwrap();
        }
        let upload = t.elapsed().as_micros() as f64 / frames as f64;
        println!("map: reveal {reveal:.0} us/frame; the old per-frame piece copies {copies:.0} us/frame ({} MB); upload with nothing changed now {upload:.1} us/frame", sink / frames as usize / 1_000_000);
    }
    // `TRS_BENCH_GPU=1`: the lighting blur on a headless Vulkan device (as the client does), the light time then includes the GPU round trip.
    let mut gpu_renderer = if std::env::var("TRS_BENCH_GPU").as_deref() == Ok("1") {
        match trs_render_vk::VulkanRenderer::new_headless(64, 64, trs_render_vk::Options { validation: false, vsync: false }) {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("no Vulkan device: {e}");
                None
            }
        }
    } else {
        None
    };
    let spots = [("spawn", spawn.0, spawn.1), ("underground", spawn.0, surface + 120), ("far surface", spawn.0 + 700, surface)];
    for (name, tx, ty) in spots {
        v.look_at_tile(tx, ty);
        let mut out = Vec::new();
        // Warm up (the first frame lights and frames the whole view).
        v.update_light(view, None);
        v.draw(view, &mut content, &r, &mut out);
        v.timings = Default::default();
        let t = Instant::now();
        let mut light_us = 0u128;
        for k in 0..frames {
            // A slow pan (4 px a frame), as a walking player.
            v.camera[0] += 4.0;
            out.clear();
            let tl = Instant::now();
            match &mut gpu_renderer {
                Some(r) => {
                    let mut gpu = |c: &mut [[f32; 3]], d: &[[f32; 3]], w: usize, h: usize, p: usize| {
                        r.blur_light(c, d, w, h, p).unwrap();
                    };
                    v.update_light(view, Some(&mut gpu));
                }
                None => v.update_light(view, None),
            }
            light_us += tl.elapsed().as_micros();
            v.draw(view, &mut content, &r, &mut out);
            let _ = k;
        }
        let total = t.elapsed().as_micros() as f64 / frames as f64;
        let d = v.timings;
        let f = d.frames.max(1) as f64;
        println!(
            "{name:12} {:.0} sprites | per frame us: light {:.0} | draw {:.0} = liquid_back {:.0} walls {:.0} tiles_non_solid {:.0} tiles_solid {:.0} trees {:.0} liquid_front {:.0} sprites {:.0} | total {:.0}",
            d.sprite_count as f64 / f,
            light_us as f64 / frames as f64,
            (d.liquid_back + d.walls + d.tiles_non_solid + d.tiles_solid + d.trees + d.liquid_front + d.sprites) as f64 / f,
            d.liquid_back as f64 / f,
            d.walls as f64 / f,
            d.tiles_non_solid as f64 / f,
            d.tiles_solid as f64 / f,
            d.trees as f64 / f,
            d.liquid_front as f64 / f,
            d.sprites as f64 / f,
            total
        );
    }
}
