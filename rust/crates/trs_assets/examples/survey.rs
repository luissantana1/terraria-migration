//! Decodes every XNB in the install with the real readers and reports counts, failures and timing (writes nothing).
//! `cargo run --release -p trs_assets --example survey`
use trs_assets::{xnb::Xnb, Font, Sound, Texture};

fn main() {
    let root = trs_assets::AssetRoot::find().unwrap_or_else(|e| panic!("{e}"));
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    let mut fails = Vec::new();
    let mut pixels = 0u64;
    let t = std::time::Instant::now();
    let mut stack = vec![root.content_dir().to_path_buf()];
    let mut total = 0;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().and_then(|e| e.to_str()) != Some("xnb") {
                continue;
            }
            total += 1;
            let bytes = std::fs::read(&p).unwrap();
            let kind = Xnb::parse(&bytes).and_then(|x| x.primary().map(|(n, _)| n.to_string()));
            let result = match kind.as_deref() {
                Ok("Texture2DReader") => Texture::from_xnb(&bytes).map(|t| pixels += (t.width * t.height) as u64),
                Ok("DynamicSpriteFontReader") => Font::from_xnb(&bytes).map(|f| {
                    println!("font {}: {} glyphs, {} pages, line {}", p.file_name().unwrap().to_string_lossy(), f.glyphs.len(), f.pages.len(), f.line_spacing)
                }),
                Ok("SoundEffectReader") => Sound::from_xnb(&bytes).map(|_| ()),
                Ok(_) => Ok(()),
                Err(e) => Err(e.clone()),
            };
            *counts.entry(kind.clone().unwrap_or_else(|_| "?".into())).or_default() += 1;
            if let Err(e) = result {
                fails.push(format!("{}: {e}", p.display()));
            }
        }
    }
    println!("{total} files, {:.1} Mpx of textures, in {:?}", pixels as f64 / 1e6, t.elapsed());
    for (k, v) in &counts {
        println!("{v:6} {k}");
    }
    println!("{} failures", fails.len());
    for f in fails.iter().take(10) {
        println!("  {f}");
    }
}
