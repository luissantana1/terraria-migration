//! Writes the size of every `Images/Item_N` sheet as `N w h` lines (the linked host's `TRS_ITEM_SIZES` table: a dedicated server has no
//! textures, so `Item.GetDrawHitbox` needs it for the held-item offsets). From the local install, not committed.
//! `cargo run --release -p trs_assets --example item_sizes -- scratch-repro/item-sizes.txt`
fn main() {
    let out = std::env::args().nth(1).expect("output path");
    let root = trs_assets::AssetRoot::find().unwrap_or_else(|e| panic!("{e}"));
    let mut text = String::new();
    for n in 0..6000 {
        let key = format!("Images/Item_{n}");
        if let Ok(bytes) = root.read(&key) {
            if let Ok(t) = trs_assets::Texture::from_xnb(&bytes) {
                text.push_str(&format!("{n} {} {}\n", t.width, t.height));
            }
        }
    }
    std::fs::write(&out, text).unwrap();
}
