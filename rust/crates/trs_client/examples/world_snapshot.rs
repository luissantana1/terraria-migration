//! Renders a view of a world headlessly and writes a PNG, to look at the world layers (plans/67-world-layers.md, 5d).
//! The world is read, never written; the PNG shows game art and stays outside the repository.
//! `cargo run --release -p trs_client --example world_snapshot -- World.wld out.png [x,y] [WxH] [zoom] [hh:mm|unlit]`
//! With `TRS_DUST=1` (and `TRS_DUST_EMITTER=x,y,type` / `TRS_GORE_EMITTER`), dust and gore run for 180 ticks first
//! (plan 69, 7b part 3); the frame is the one after them.

use std::time::{Duration, Instant};

use trs_client::background::Background;
use trs_client::content::Content;
use trs_client::effects::Effects;
use trs_client::npcs::{self, Npcs};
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
        fx.load_world(&view.world, None);
        fx
    });
    let mut npcs = Npcs::from_env();
    // TRS_BG=1 (plan 69, 7f1c, 7f3): the background state ticks with the frames and its sprites are drawn first.
    let mut bg = Background::from_env();
    if let Some(b) = bg.as_mut() {
        b.set_world(&view.world);
    }
    let entity_alpha: f32 = std::env::var("TRS_ENTITY_ALPHA").ok().and_then(|s| s.parse().ok()).unwrap_or(0.5);
    // Dust, gore and NPCs need this many ticks after every texture has loaded before the frame is taken (an NPC frame
    // advances only once its sheet is loaded, so the ticks are counted from then; each loop pass is one tick).
    let ticks_needed = if effects.is_some() || npcs.is_some() || bg.is_some() { 180 } else { 0 };
    let mut ready_ticks = 0;
    let tick = Duration::from_secs_f64(1.0 / 60.0);
    // Draw until every texture the view needs has arrived and uploaded.
    loop {
        content.pump(&mut renderer);
        sprites.clear();
        if let Some(n) = &mut npcs {
            n.prepare(&mut content, &renderer, &|id| renderer.texture_size(id));
        }
        if let Some(fx) = &mut effects {
            fx.advance(&mut view, (w, h), tick, &mut content, &renderer, &|id| renderer.texture_size(id));
            fx.behind(&mut view, (w, h));
        }
        if let Some(b) = &mut bg {
            b.advance(&view, (w, h), tick);
        }
        if let Some(b) = &mut bg {
            // The background's sprites come before the world tiles (7f3, `TRS_BG=1`), as in the client.
            b.draw(view.zoom, &mut content, &renderer, &|id| renderer.texture_size(id), &mut sprites);
        }
        view.draw((w, h), &mut content, &renderer, &mut sprites);
        if let Some(n) = &mut npcs {
            let mut pending = n.advance(tick);
            n.attach_emote_contexts(&mut pending, &view.world);
            match &mut effects {
                Some(fx) => fx.spawn_npc_effects(&view, (w, h), &pending),
                None => n.note_unwired(npcs::unwired_without_effects(&pending)),
            }
            n.draw(&view, (w, h), entity_alpha, None, trs_client::npcs::Part::Usual, &mut sprites);
            let boxes = n.stand_in_views();
            trs_client::entities::stand_ins(&boxes, entity_alpha, &mut sprites);
        }
        if let Some(fx) = &mut effects {
            fx.front(&view, (w, h), &mut content, &renderer, &|id| renderer.texture_size(id), None, &mut sprites);
            let pose = |kind, index| npcs.as_ref().and_then(|n| n.pose(kind, index, entity_alpha));
            fx.bubbles(&view, (w, h), &mut content, &renderer, &|id| renderer.texture_size(id), &pose, &mut sprites);
        }
        let sky = view.sky_color.map(|v| v as f32 / 255.0);
        renderer.render(&Scene { clear_color: [sky[0], sky[1], sky[2], 1.0], sprites: &sprites, misc: &[], screen: &[] }).unwrap();
        let fx_waiting = effects.as_ref().map_or(0, |fx| fx.waiting);
        let npc_waiting = npcs.as_ref().map_or(0, |n| n.frame.waiting as usize);
        let npc_loading = npcs.as_ref().map_or(0, |n| n.textures_loading());
        let ready = view.waiting == 0 && renderer.pending_uploads() == 0 && fx_waiting == 0 && npc_waiting == 0 && npc_loading == 0;
        if ready {
            ready_ticks += 1;
        }
        if ready && ready_ticks >= ticks_needed {
            break;
        }
        std::thread::sleep(Duration::from_millis(4));
        assert!(start.elapsed() < Duration::from_secs(30), "textures did not arrive: {}", content.report());
    }
    let sky = view.sky_color.map(|v| v as f32 / 255.0);
    renderer.render(&Scene { clear_color: [sky[0], sky[1], sky[2], 1.0], sprites: &sprites, misc: &[], screen: &[] }).unwrap();
    let px = renderer.read_pixels().unwrap().unwrap();
    let s = renderer.stats();
    eprintln!(
        "{} sprites at tile {at:?}; validation errors {} warnings {}; {}",
        sprites.len(),
        s.validation_errors,
        s.validation_warnings,
        content.report()
    );
    if let Some(n) = &npcs {
        eprintln!("[client] {}", n.report());
    }
    if let Some(fx) = &effects {
        eprintln!("[client] {}", fx.summary());
    }
    if let Some(b) = &bg {
        eprintln!("[client] {}", b.report());
    }
    trs_client::png::write(out, w, h, &px);
}
