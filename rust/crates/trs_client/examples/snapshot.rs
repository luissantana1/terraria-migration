//! Renders real sheets and text from the install headlessly and writes a PNG, to look at what the renderer draws
//! (the file stays outside the repository: it shows game art).
//! `cargo run --release -p trs_client --example snapshot -- out.png [Images/Tiles_0 Images/Tiles_1 ...]`

use std::io::Write;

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
        sprites.push(Sprite { texture: id, src: [0.0, 0.0, sw, sh], dst: [x, 60.0, sw, sh], color: [1.0; 4] });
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
            sprites.push(Sprite { texture: pages[&g.page], src: [sx, sy, sw, sh], dst: [16.0 + g.x + dx, 16.0 + g.y + dy, sw, sh], color: c });
        }
    }
    let (tw, th) = font.measure(text);
    sprites.push(Sprite::solid(16.0, 16.0 + th, tw, 2.0, [1.0, 0.3, 0.3, 0.8]));
    let scene = Scene { clear_color: [0.10, 0.14, 0.22, 1.0], sprites: &sprites };
    for _ in 0..20 {
        r.render(&scene).unwrap();
    }
    let px = r.read_pixels().unwrap().unwrap();
    let s = r.stats();
    eprintln!("validation errors {} warnings {}; textures {}/{}", s.validation_errors, s.validation_warnings, s.textures_ready, s.textures);
    write_png(out, w, h, &px);
}

/// A PNG with stored (uncompressed) deflate blocks: enough for a look, no dependency.
fn write_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    }
    let mut raw = Vec::with_capacity((w * 4 + 1) as usize * h as usize);
    for row in rgba.chunks((w * 4) as usize) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    for (i, block) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend_from_slice(&(block.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    std::fs::File::create(path).unwrap().write_all(&png).unwrap();
}
