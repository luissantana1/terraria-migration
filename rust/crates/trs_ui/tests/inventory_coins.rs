//! The coins of the inventory (plan 70, 8d3c): the grid with a coin in slot 0 (no longer a layer failure), the coin row (slots 50-53,
//! context 1), the "Coins" and "Ammo" labels, the trash slot with a coin, and the hotbar with a coin (contexts 13 and 36 with the
//! default coin state). Positions follow `DrawInventory` (Main.cs 41905-41926, 42638-42672) and `ItemSlot.Draw` (ItemSlot.cs 2500-2503).
//!
//! The backgrounds come from the probe's asset lists (`tests/data/inv_invgrid_assets.txt`, `hb_hotbarscale_u075_assets.txt`); the
//! coin textures come from `coin::COIN_TEXTURES` (the extracted sizes). Text needs the game's install (skipped without it).

mod common;

use std::path::Path;

use terraria_rs::item_record::ItemRecord;
use trs_render::ui::{Affine2, UiBatch, UiCall};
use trs_render::{Blend, SpriteSampler};
use trs_ui::coin::{add_coin_textures, CoinSlotState};
use trs_ui::draw::{Assets, Tex};
use trs_ui::inworld::{inventory_ammo_label, inventory_coin_row, inventory_coins_label, inventory_grid, inventory_trash};
use trs_ui::slot::{draw_hotbar_slot, InvItem, SlotDraw, SlotFrame};
use trs_ui::textdraw::TextInput;

use common::load_text_fonts;

fn frame() -> SlotFrame {
    SlotFrame {
        selected_item: 5,
        hotbar: 0,
        has_override: false,
        inventory_back: [255, 255, 255, 255],
        mouse_text_colour: 255,
        ess_scale: 1.0,
        g_fade: 0,
        disco: [255, 0, 0],
        new_and_shiny_override: false,
        lit: None,
        do_glowing_mouse_item_draw: false,
        owned_notification_projectiles: false,
        potion_delay: 0,
        potion_delay_time: 1,
        mana_potion_delay: 0,
        item_ticks: 0,
    }
}

fn item(type_: i32, stack: i32) -> InvItem {
    let mut rec = ItemRecord::default();
    rec.type_ = type_;
    rec.stack = stack;
    rec.glow_mask = -1; // no glow mask (the fixtures' value for a plain item)
    InvItem { item: rec, color: [255, 255, 255, 255], animated: false }
}

/// The UI assets of the probe's lists (name, width, height per line) plus the coin textures.
fn assets(lists: &[&str]) -> Assets {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let mut a = Assets::new();
    for list in lists {
        let text = std::fs::read_to_string(dir.join(list)).expect("asset list");
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() == 3 {
                a.add(f[0], f[1].parse().unwrap(), f[2].parse().unwrap());
            }
        }
    }
    add_coin_textures(&mut a);
    a.add("Images/UI/Glyphs_0", 700, 84);
    a
}

fn batch() -> UiBatch {
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, Some(Affine2::scale(1.0))).unwrap();
    b
}

/// The texture calls of `texture` as `(src, dst)`, in order.
fn texture_draws(b: &UiBatch, texture: Tex) -> Vec<(Option<[i32; 4]>, trs_render::ui::Dst, [f32; 2])> {
    b.calls()
        .iter()
        .filter_map(|c| match c {
            UiCall::Texture { texture: t, src, dst, scale, .. } if *t == texture.id => Some((*src, *dst, *scale)),
            _ => None,
        })
        .collect()
}

#[test]
fn grid_with_a_coin_in_slot_zero_draws() {
    let mut a = assets(&["inv_invgrid_assets.txt"]);
    let Some(fonts) = load_text_fonts(&mut a, "inventory_coins") else { return };
    let mut grid = vec![item(0, 0); 50];
    grid[0] = item(71, 5); // a copper coin in slot 0: before 8d3c the layer failed with SlotDrawError::Coin
    let mut coin = CoinSlotState::default();
    let mut b = batch();
    inventory_grid(&mut b, &a, &fonts, &TextInput::default(), &frame(), &grid, &mut coin, None).expect("the grid draws a coin");
    // The coin's frame 0 of Coin_0 (12 x 112: frames of 12 x 14) at the slot centre, scale 0.85 (the grid's scale).
    let coins = texture_draws(&b, a.get("Images/Coin_0"));
    assert_eq!(coins.len(), 1);
    assert_eq!(coins[0].0, Some([0, 0, 12, 14]));
    assert_eq!(coins[0].2, [0.85, 0.85]);
}

#[test]
fn coin_in_the_trash_slot_draws() {
    let mut a = assets(&["inv_invtrash_assets.txt"]);
    let Some(fonts) = load_text_fonts(&mut a, "inventory_coins_trash") else { return };
    let mut coin = CoinSlotState::default();
    let mut b = batch();
    inventory_trash(&mut b, &a, &fonts, &TextInput::default(), &frame(), item(73, 2), [0, 0], false, &mut coin).expect("the trash slot draws a coin");
    assert_eq!(texture_draws(&b, a.get("Images/Coin_2")).len(), 1);
}

#[test]
fn coin_row_positions_follow_vanilla() {
    let mut a = assets(&["inv_invammo_assets.txt"]);
    let Some(fonts) = load_text_fonts(&mut a, "inventory_coin_row") else { return };
    let items = [item(71, 1), item(72, 2), item(73, 3), item(74, 4)];
    let mut coin = CoinSlotState::default();
    let mut b = batch();
    inventory_coin_row(&mut b, &a, &fonts, &TextInput::default(), &frame(), &items, &mut coin).expect("the coin row draws");
    // (int)(85 + n * 56 * 0.6 + 20): 105, 138, 172, 205 at x 497 (Main.cs 42643-42655).
    let bg = texture_draws(&b, a.get("Images/Inventory_Back"));
    let dsts: Vec<_> = bg.iter().map(|(_, d, _)| *d).collect();
    let want: Vec<_> = [105.0f32, 138.0, 172.0, 205.0].iter().map(|&y| trs_render::ui::Dst::Pos([497.0, y])).collect();
    assert_eq!(dsts, want);
    // Each coin is drawn in its own frame of its own sheet, scale 0.6 (the row's scale).
    for (n, want_tex) in ["Images/Coin_0", "Images/Coin_1", "Images/Coin_2", "Images/Coin_3"].iter().enumerate() {
        let d = texture_draws(&b, a.get(want_tex));
        assert_eq!(d.len(), 1, "coin {n}");
        assert_eq!(d[0].2, [0.6, 0.6], "coin {n} scale");
    }
}

#[test]
fn coin_labels_are_drawn_at_vanilla_positions() {
    let mut a = assets(&["inv_invammo_assets.txt"]);
    let Some(fonts) = load_text_fonts(&mut a, "inventory_labels") else { return };
    let mut b = batch();
    inventory_coins_label(&mut b, &fonts, &frame()).unwrap();
    inventory_ammo_label(&mut b, &fonts, &frame()).unwrap();
    let texts: Vec<(String, [f32; 2], [f32; 2], [u8; 4])> = b
        .calls()
        .iter()
        .filter_map(|c| match c {
            UiCall::Text { text, pos, scale, color, .. } => Some((text.clone(), *pos, *scale, *color)),
            _ => None,
        })
        .collect();
    assert!(!texts.is_empty(), "the labels draw text");
    // The English strings are the literals, so the width ratio is 1: scale 0.75 and the baseline y 84 (Main.cs 42638-42659).
    let coins: Vec<_> = texts.iter().filter(|t| t.0 == "Coins").collect();
    let ammo: Vec<_> = texts.iter().filter(|t| t.0 == "Ammo").collect();
    assert!(!coins.is_empty() && !ammo.is_empty(), "both labels: {texts:?}");
    assert_eq!(coins[0].1, [496.0, 84.0]);
    assert_eq!(coins[0].2, [0.75, 0.75]);
    assert_eq!(ammo[0].1, [532.0, 84.0]);
    assert_eq!(ammo[0].2, [0.75, 0.75]);
    // mouseTextColor in all four channels (255 in the test frame).
    assert_eq!(coins[0].3, [255, 255, 255, 255]);
}

#[test]
fn hotbar_with_a_coin_draws_the_coin() {
    let mut a = assets(&["hb_hotbarscale_u075_assets.txt"]);
    let Some(fonts) = load_text_fonts(&mut a, "hotbar_coin") else { return };
    let mut b = batch();
    let it = item(72, 3);
    let d = SlotDraw { link_point_id: -1, item: it.item, color: it.color, context: 13, slot: 2, position: [0.0, 0.0], light: [0, 0, 0, 0], scale: 1.0, count: -1, animated: false, pulse: 0, glow: Default::default() };
    draw_hotbar_slot(&mut b, &a, &fonts, &frame(), &d, &TextInput::default()).expect("the hotbar draws a coin");
    // Coin_1 (12 x 128: frames 12 x 16), frame 0, centred in the 52 x 52 background (centre 26, 26), scale 1.
    let coins = texture_draws(&b, a.get("Images/Coin_1"));
    assert_eq!(coins.len(), 1);
    assert_eq!(coins[0].0, Some([0, 0, 12, 16]));
    assert_eq!(coins[0].1, trs_render::ui::Dst::Pos([26.0, 26.0]));
}
