//! Renders a view of a world headlessly and writes a PNG, to look at the world layers (plans/67-world-layers.md, 5d).
//! The world is read, never written; the PNG shows game art and stays outside the repository.
//! `cargo run --release -p trs_client --example world_snapshot -- World.wld out.png [x,y] [WxH] [zoom] [hh:mm|unlit]`

use std::time::{Duration, Instant};

use trs_client::content::Content;
use trs_client::world_view::WorldView;
use trs_render::{Renderer, Scene};
use trs_render_vk::{Options, VulkanRenderer};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let world = trs_world::wld::load(std::path::Path::new(&args[1])).unwrap_or_else(|e| panic!("{e}"));
    let out = &args[2];
    let at: (i32, i32) = args
        .get(3)
        .and_then(|s| s.split_once(',').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())))
        .unwrap_or(world.spawn);
    let (w, h): (u32, u32) = args
        .get(4)
        .and_then(|s| s.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())))
        .unwrap_or((960, 540));
    let mut renderer = VulkanRenderer::new_headless(w, h, Options { validation: true, vsync: false }).unwrap();
    let mut content = Content::new();
    let mut view = WorldView::new(world, 1);
    view.look_at_tile(at.0, at.1);
    view.zoom_by(args.get(5).map_or(1.0, |z| z.parse::<f32>().unwrap()) - 1.0);
    match args.get(6).map(String::as_str) {
        Some("unlit") => view.lighting = None,
        Some(t) => {
            let (h, m) = t.split_once(':').unwrap();
            view.set_clock(h.parse::<f64>().unwrap() + m.parse::<f64>().unwrap() / 60.0);
        }
        None => {}
    }
    let mut sprites = Vec::new();
    let start = Instant::now();
    // Draw until every texture the view needs has arrived and uploaded.
    loop {
        content.pump(&mut renderer);
        sprites.clear();
        view.draw((w, h), &mut content, &renderer, &mut sprites);
        let sky = view.sky_color.map(|v| v as f32 / 255.0);
        renderer.render(&Scene { clear_color: [sky[0], sky[1], sky[2], 1.0], sprites: &sprites }).unwrap();
        if view.waiting == 0 && renderer.pending_uploads() == 0 {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "textures did not arrive: {}", content.report());
    }
    let sky = view.sky_color.map(|v| v as f32 / 255.0);
    renderer.render(&Scene { clear_color: [sky[0], sky[1], sky[2], 1.0], sprites: &sprites }).unwrap();
    let px = renderer.read_pixels().unwrap().unwrap();
    let s = renderer.stats();
    eprintln!(
        "{} sprites at tile {at:?}; validation errors {} warnings {}; {}",
        sprites.len(),
        s.validation_errors,
        s.validation_warnings,
        content.report()
    );
    trs_client::png::write(out, w, h, &px);
}
