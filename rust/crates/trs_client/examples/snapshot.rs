//! Renders real sheets and text from the install headlessly and writes a PNG, to look at what the renderer draws
//! (the file stays outside the repository: it shows game art).
//! `cargo run --release -p trs_client --example snapshot -- out.png [Images/Tiles_0 Images/Tiles_1 ...]`

use trs_assets::{atlas, AssetRoot, Font, Texture};
use trs_render::{premultiply, Renderer, Scene, Sprite, TextureData};
use trs_render_vk::{Options, VulkanRenderer};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args.first().expect("output path");
    let keys: Vec<&str> = if args.len() > 1 {
        args[1..].iter().map(String::as_str).collect()
    } else {
        vec!["Images/Tiles_0", "Images/Tiles_1", "Images/Wall_2", "Images/Item_1"]
    };
    let root = AssetRoot::find().unwrap_or_else(|e| panic!("{e}"));
    let (w, h) = (960u32, 540u32);
    let mut r = VulkanRenderer::new_headless(w, h, Options { validation: true, vsync: false }).unwrap();
    let pad = |t: &Texture| {
        let e = atlas::extrude(t, atlas::PAD);
        TextureData { width: e.width, height: e.height, pad: atlas::PAD, rgba: e.rgba }
    };
    let mut sprites = Vec::new();
    let mut x = 16.0;
    for key in &keys {
        let t = Texture::from_xnb(&root.read(key).unwrap()).unwrap();
        let id = r.add_texture(pad(&t)).unwrap();
        // Each sheet at 1:1, clipped to a 300 px tall strip.
        let sh = (t.height as f32).min(300.0);
        let sw = (t.width as f32).min(300.0);
        sprites.push(Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners: None, texture: id, src: [0.0, 0.0, sw, sh], dst: [x, 60.0, sw, sh], color: [1.0; 4], shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point });
        x += sw + 16.0;
    }
    let font = Font::from_xnb(&root.read("Fonts/Mouse_Text").unwrap()).unwrap();
    let mut placed = Vec::new();
    let text = "Terraria: the Rust renderer draws the game's own sheets and font.";
    font.layout(text, &mut placed);
    let mut pages = std::collections::HashMap::new();
    for g in &placed {
        pages.entry(g.page).or_insert_with(|| r.add_texture(pad(&font.pages[g.page as usize])).unwrap());
    }
    let border = premultiply([0.0, 0.0, 0.0, 1.0]);
    for (dx, dy, c) in [(-2.0, 0.0, border), (2.0, 0.0, border), (0.0, -2.0, border), (0.0, 2.0, border), (0.0, 0.0, [1.0, 1.0, 0.85, 1.0])] {
        for g in &placed {
            let [sx, sy, sw, sh] = g.src.map(|v| v as f32);
            sprites.push(Sprite { rot: 0.0, origin: [0.0; 2], flip_x: false, flip_y: false, blend: trs_render::Blend::Alpha, corners: None, texture: pages[&g.page], src: [sx, sy, sw, sh], dst: [16.0 + g.x + dx, 16.0 + g.y + dy, sw, sh], color: c, shader: trs_render::ShaderId::NONE, params: [0.0; 8], dye: None, dye_image: None, clip: None, sampler: trs_render::SpriteSampler::Point });
        }
    }
    let (tw, th) = font.measure(text);
    sprites.push(Sprite::solid(16.0, 16.0 + th, tw, 2.0, [1.0, 0.3, 0.3, 0.8]));
    let scene = Scene { clear_color: [0.10, 0.14, 0.22, 1.0], sprites: &sprites, misc: &[], screen: &[] };
    for _ in 0..20 {
        r.render(&scene).unwrap();
    }
    let px = r.read_pixels().unwrap().unwrap();
    let s = r.stats();
    eprintln!("validation errors {} warnings {}; textures {}/{}", s.validation_errors, s.validation_warnings, s.textures_ready, s.textures);
    trs_client::png::write(out, w, h, &px);
}
