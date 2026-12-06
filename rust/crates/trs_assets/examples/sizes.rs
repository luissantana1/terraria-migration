//! Texture sizes per group of sheets (writes nothing). `cargo run --release -p trs_assets --example sizes`
fn main() {
    let root = trs_assets::AssetRoot::find().unwrap_or_else(|e| panic!("{e}"));
    let dir = root.content_dir().join("Images");
    let mut groups = std::collections::BTreeMap::<String, (usize, u64, u32, u32)>::new();
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_stem().unwrap().to_string_lossy().to_string();
        if p.is_dir() { continue; }
        let group = name.split('_').next().unwrap().to_string();
        let t = trs_assets::Texture::from_xnb(&std::fs::read(&p).unwrap()).unwrap();
        let g = groups.entry(group).or_default();
        g.0 += 1; g.1 += (t.width * t.height) as u64; g.2 = g.2.max(t.width); g.3 = g.3.max(t.height);
    }
    let mut v: Vec<_> = groups.into_iter().collect();
    v.sort_by_key(|(_, g)| std::cmp::Reverse(g.1));
    for (k, (n, px, w, h)) in v.iter().take(25) { println!("{k:20} {n:5} files {:8.1} Mpx  max {w}x{h}", *px as f64 / 1e6); }
}
