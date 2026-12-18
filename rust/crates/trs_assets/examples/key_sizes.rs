//! Real sizes of texture keys read through `trs_assets` (writes nothing). The fixtures in the UI crates copy these numbers.
//! `cargo run --release -p trs_assets --example key_sizes -- Images/UI/Glyphs_0 Images/Coin_0`
//! Keys are content keys (`Images/...`, forward slashes); a key that is not a texture prints its error.
use trs_assets::{AssetRoot, Texture};

fn main() {
    let root = AssetRoot::find().unwrap_or_else(|e| panic!("{e}"));
    for key in std::env::args().skip(1) {
        let result = root.read(&key).map_err(|e| e.to_string()).and_then(|bytes| Texture::from_xnb(&bytes).map_err(|e| e.to_string()));
        match result {
            Ok(t) => println!("{key} {}x{}", t.width, t.height),
            Err(e) => println!("{key} error: {e}"),
        }
    }
}
