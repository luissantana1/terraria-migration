//! Headless check of the entity stand-ins (plan 69, 7a): one NPC moving from x 10 to x 50 is drawn at three
//! interpolation alphas, and the frame is read back pixel by pixel. Nothing is shown on screen.
//! `cargo run --release -p trs_client --example entities`

use trs_client::entities::stand_ins;
use trs_present::entity::{EntityView, Kind};
use trs_render::{Renderer, Scene};
use trs_render_vk::{Options, VulkanRenderer};

fn pixel(px: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

fn main() {
    let (w, h) = (64u32, 16u32);
    // The client's own source (plan 69 7a): `TRS_SNAPSHOT_DUMP` names the oracle's dump, else the fixture.
    let source = trs_client::entities::source();
    println!("source: {} entities ({} npc, {} projectile)", source.len(),
        source.iter().filter(|e| e.kind == Kind::Npc).count(), source.iter().filter(|e| e.kind == Kind::Projectile).count());
    let mut r = VulkanRenderer::new_headless(w, h, Options { validation: true, vsync: false }).expect("a Vulkan device");
    let npc = EntityView { kind: Kind::Npc, type_: 1, prev: [10.0, 4.0], cur: [50.0, 4.0], size: [8.0, 8.0], alpha: 0 };
    let invisible = EntityView { alpha: 255, prev: [0.0, 12.0], cur: [0.0, 12.0], size: [4.0, 4.0], ..npc };
    let mut failures = 0;
    for (alpha, x_expected) in [(0.0f32, 10u32), (0.5, 30), (1.0, 50)] {
        let mut sprites = Vec::new();
        stand_ins(&[npc, invisible], alpha, &mut sprites);
        let scene = Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] };
        r.render(&scene).unwrap();
        r.render(&scene).unwrap();
        let px = r.read_pixels().unwrap().unwrap();
        let inside = pixel(&px, w, x_expected + 2, 6);
        let before = pixel(&px, w, x_expected.saturating_sub(3), 6);
        let ok = inside[0] > 200 && inside[1] < 80 && before == [0, 0, 0, 255];
        if !ok {
            failures += 1;
        }
        println!("alpha {alpha}: box at x {x_expected}: inside {inside:?}, just left of it {before:?} -> {}", if ok { "ok" } else { "FAIL" });
    }
    // The invisible entity (alpha 255) draws nothing, anywhere.
    let mut sprites = Vec::new();
    stand_ins(&[invisible], 0.0, &mut sprites);
    let px = {
        r.render(&Scene { clear_color: [0.0, 0.0, 0.0, 1.0], sprites: &sprites, misc: &[], screen: &[] }).unwrap();
        r.read_pixels().unwrap().unwrap()
    };
    let lit = px.chunks(4).filter(|p| p[0] != 0 || p[1] != 0 || p[2] != 0).count();
    println!("invisible entity: {lit} lit pixels");
    if lit != 0 {
        failures += 1;
    }
    let s = r.stats();
    println!("validation errors {} warnings {}", s.validation_errors, s.validation_warnings);
    assert!(failures == 0 && s.validation_errors == 0 && s.validation_warnings == 0, "entity stand-in check failed");
    println!("RESULT: PASS");
}
