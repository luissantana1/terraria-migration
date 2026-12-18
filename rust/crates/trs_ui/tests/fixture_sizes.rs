//! The real sizes of the textures the UI fixtures copy (plan 72, owed item 16). The numbers were read from the game's content
//! through `trs_assets` (`cargo run --release -p trs_assets --example key_sizes -- <keys>`) and written into the fixtures;
//! this test checks them again against the install. Skipped without a content folder.

use trs_assets::{AssetRoot, Texture};

const REAL: [(&str, u32, u32); 19] = [
    ("Images/UI/Glyphs_0", 700, 84),
    ("Images/Coin_0", 12, 112),
    ("Images/Coin_1", 12, 128),
    ("Images/Coin_2", 12, 144),
    ("Images/Coin_3", 14, 144),
    ("Images/ColorBar", 178, 16),
    ("Images/UI/Achievements", 1054, 1186),
    ("Images/UI/Achievement_Borders", 72, 72),
    ("Images/UI/Achievement_Categories", 136, 68),
    ("Images/Inventory_Back13", 52, 52),
    ("Images/UI/Bestiary/Icon_Locked", 24, 34),
    ("Images/UI/CharCreation/Separator1", 6, 4),
    ("Images/UI/DisplaySlots_10", 32, 32),
    ("Images/UI/PanelBackground", 28, 28),
    ("Images/UI/PanelBorder", 28, 28),
    ("Images/UI/Scrollbar", 20, 16),
    ("Images/UI/ScrollbarInner", 20, 16),
    ("Images/UI/WorldCreation/IconSizeSmall", 32, 32),
    ("Images/UI/InfoIcon_13", 18, 18),
];

#[test]
fn fixture_sizes_are_the_install_sizes() {
    let Ok(root) = AssetRoot::find() else {
        eprintln!("fixture sizes: no content folder, skipped");
        return;
    };
    for (key, w, h) in REAL {
        let file = root.read(key).unwrap_or_else(|e| panic!("{key}: {e}"));
        let t = Texture::from_xnb(&file).unwrap_or_else(|e| panic!("{key}: {e}"));
        assert_eq!((t.width, t.height), (w, h), "{key}");
    }
}
