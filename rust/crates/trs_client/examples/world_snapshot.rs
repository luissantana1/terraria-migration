//! Renders a view of a world headlessly and writes a PNG, to look at the world layers (plans/67-world-layers.md, 5d).
//! The world is read, never written; the PNG shows game art and stays outside the repository.
//! `cargo run --release -p trs_client --example world_snapshot -- World.wld out.png [x,y] [WxH] [zoom] [hh:mm|unlit]`
//! With `TRS_DUST=1` (and `TRS_DUST_EMITTER=x,y,type` / `TRS_GORE_EMITTER`), dust and gore run for 180 ticks first
//! (plan 69, 7b part 3); the frame is the one after them.

use std::time::{Duration, Instant};

use trs_client::content::Content;
use trs_client::effects::Effects;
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
    let mut effects = Effects::from_env().map(|mut fx| {
        fx.load_world(&view.world);
        fx
    });
    // Dust and gore need this many ticks before the frame is taken; each loop pass is one tick.
    let ticks_needed = if effects.is_some() { 180 } else { 0 };
    let mut ticks = 0;
    let tick = Duration::from_secs_f64(1.0 / 60.0);
    // Draw until every texture the view needs has arrived and uploaded.
    loop {
        content.pump(&mut renderer);
        sprites.clear();
        if let Some(fx) = &mut effects {
            fx.advance(&mut view, (w, h), tick, &mut content, &renderer, &|id| renderer.texture_size(id));
            fx.behind(&mut view, (w, h));
        }
        view.draw((w, h), &mut content, &renderer, &mut sprites);
        if let Some(fx) = &mut effects {
            fx.front(&view, (w, h), &mut content, &renderer, &mut sprites);
        }
        let sky = view.sky_color.map(|v| v as f32 / 255.0);
        renderer.render(&Scene { clear_color: [sky[0], sky[1], sky[2], 1.0], sprites: &sprites }).unwrap();
        ticks += 1;
        let fx_waiting = effects.as_ref().map_or(0, |fx| fx.waiting);
        if view.waiting == 0 && renderer.pending_uploads() == 0 && fx_waiting == 0 && ticks >= ticks_needed {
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
