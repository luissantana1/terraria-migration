//! The hotbar slot draw (plan 70, 8d1a1): `trs_ui::slot::draw_hotbar_slot` for the ten hotbar slots of the vanilla probe fixture
//! (`UI_RECORD=1 UI_STATE=hotbar1|hotbar2`, `csharp/spike/headless/DrawRecordProbe.cs`, `ProbeHotbarFixture`; run folders
//! `reports/tmp-8/ui-<state>-a1`, made by `tools/ui-inworld-run.sh a1 <state>`; the b1 run is cmp-equal). The data (`tests/data/slots_<state>_*.txt`) comes
//! from `tools/ui-slot-check.py`: the probe's item fields (`[slot-fixture]`), the client values (`[slot-client]`), the canonical
//! draw lines of `DrawInterface_30_Hotbar` and the texture sizes. The inputs per slot are the vanilla layer's own values read from
//! the record: each slot's position and scale come from its background draw (the layer's `hotbarScale[i]`), and the light colour is
//! `(255, 255, 255, 75 + 150 * scale)` (Main.cs 44530-44531), as the layer computes it. The host's hotbar count is the
//! `[slot-fixture]` `hotbarCount` (`SimHost.HotbarCountOf`, the rule the producer carries).
//!
//! `hotbar1` (ammo, bait, tile wand, paint, potions, favorited, newAndShiny, a dyed item, an empty slot), `hotbar2` (the same with the
//! selected overlay, context 36) and `hotbar3` (a flexible tile wand and a DD2 summon count) are the three checked states.
//! Checked per call: every draw line the port makes (the background, the icon and its dye pass, the cooldown overlays, the
//! count, stack and hotkey texts) equals vanilla's line for the same call, in order, with the batch line. Not compared: the layer's
//! own name text (`MouseText`, `GUIHotbarDrawInner`, the hotbar layer port of 8d1a2) and the glyph lines (`G`) of the text draw.
//! Needs the game's install for the fonts (skipped without it, as the other text tests; TRS_REQUIRE_GPU=1 makes it required).

mod common;

use std::collections::HashMap;

use terraria_rs::item_record::ItemRecord;
use trs_render::ui::{Affine2, UiBatch};
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::slot::{draw_hotbar_slot, SlotDraw, SlotFrame};
use trs_ui::textdraw::TextInput;

use common::{draw_lines, load_text_fonts};

const FIXTURE1: &str = include_str!("data/slots_hotbar1_fixture.txt");
const CANON1: &str = include_str!("data/slots_hotbar1_hotbar.txt");
const ASSETS1: &str = include_str!("data/slots_hotbar1_assets.txt");
const FIXTURE2: &str = include_str!("data/slots_hotbar2_fixture.txt");
const CANON2: &str = include_str!("data/slots_hotbar2_hotbar.txt");
const ASSETS2: &str = include_str!("data/slots_hotbar2_assets.txt");
const FIXTURE3: &str = include_str!("data/slots_hotbar3_fixture.txt");
const CANON3: &str = include_str!("data/slots_hotbar3_hotbar.txt");
const ASSETS3: &str = include_str!("data/slots_hotbar3_assets.txt");

/// `key=value` tokens of one probe line (the value may contain `,` and `/`).
fn fields(line: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for tok in line.split_whitespace() {
        if let Some((k, v)) = tok.split_once('=') {
            m.insert(k.to_string(), v.to_string());
        }
    }
    m
}

fn num<T: std::str::FromStr>(m: &HashMap<String, String>, k: &str) -> T
where
    T::Err: std::fmt::Debug,
{
    m.get(k).unwrap_or_else(|| panic!("fixture field {k} missing")).parse().unwrap_or_else(|e| panic!("fixture field {k}: {e:?}"))
}

fn rgba4(v: &str) -> [u8; 4] {
    let p: Vec<u8> = v.split(',').map(|x| x.parse().expect("colour channel")).collect();
    [p[0], p[1], p[2], p[3]]
}

/// A canonical `T` line's position (`P<hex x>,<hex y>`) and scale (`<hex>,<hex>`, f32 bits) as floats.
fn bits(hex: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(hex, 16).expect("f32 bits"))
}

/// Per background draw of the section (the ten slots, then the selected overlay when vanilla drew it), the layer's values read from
/// the draw: (position, scale).
fn background_inputs(canon: &str) -> Vec<([f32; 2], f32)> {
    let mut out = Vec::new();
    for line in canon.lines() {
        if !line.starts_with("T Images/Inventory_Back") {
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        // T <tex> <size> <src> <dst> <colour> <rot> <origin> <scale> <fx> <depth> <blend> <sampler> <clip> <drawn>
        let dst = f[4];
        let p: Vec<&str> = dst[1..].split(',').collect();
        let scale: Vec<&str> = f[8].split(',').collect();
        assert_eq!(scale[0], scale[1], "the background is drawn with a uniform scale");
        out.push(([bits(p[0]), bits(p[1])], bits(scale[0])));
    }
    assert!(out.len() == 10 || out.len() == 11, "ten hotbar backgrounds (and the overlay) in the vanilla section");
    out
}

#[test]
fn hotbar1_slots_equal_vanilla() {
    check_state(FIXTURE1, CANON1, ASSETS1, "hotbar1");
}

/// `hotbar2`: the same items with an active override, so the layer also draws the selected overlay (context 36, the item at
/// `selectedItem`, after the ten slots; ItemSlot.cs case 36 sets the selected flag and draws as context 13).
#[test]
fn hotbar2_overlay_equals_vanilla() {
    check_state(FIXTURE2, CANON2, ASSETS2, "hotbar2");
}

/// `hotbar3`: the count rules hotbar1 does not cover: a flexible tile wand in slot 0 (Coral) and a DD2 summon in slot 9 (its
/// energy crystals are counted from the inventory). The host's count (`hotbarCount`) is the input; vanilla's count text is the check.
#[test]
fn hotbar3_count_rules_equal_vanilla() {
    check_state(FIXTURE3, CANON3, ASSETS3, "hotbar3");
}

fn check_state(fixture_text: &str, canon: &str, assets_text: &str, state: &str) {
    let mut assets = Assets::new();
    for line in assets_text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        assets.add(f[0], f[1].parse().unwrap(), f[2].parse().unwrap());
    }
    assets.add("Images/UI/Glyphs_0", 700, 84);
    let Some(fonts) = load_text_fonts(&mut assets, state) else {
        return;
    };

    let mut fixture = fixture_text.lines();
    let mut items = Vec::new();
    for _ in 0..10 {
        let m = fields(fixture.next().expect("ten slot lines"));
        let mut rec = ItemRecord::default();
        rec.type_ = num(&m, "type");
        rec.stack = num(&m, "stack");
        rec.favorited = num::<u8>(&m, "favorited");
        rec.new_and_shiny = num::<u8>(&m, "newAndShiny");
        rec.potion = num::<u8>(&m, "potion");
        rec.heal_mana = num(&m, "healMana");
        rec.alpha = num(&m, "alpha");
        rec.glow_mask = num(&m, "glowMask");
        rec.shoot = num(&m, "shoot");
        rec.dye = num::<u8>(&m, "dye");
        rec.prefix = num::<u8>(&m, "prefix");
        items.push((rec, rgba4(&m["color"]), num::<i32>(&m, "hotbarCount"), num::<i32>(&m, "animated") != 0));
    }
    let c = fields(fixture.next().expect("the client line"));
    let frame = SlotFrame {
        selected_item: num(&c, "selected"),
        hotbar: num(&c, "hotbar"),
        has_override: num::<i32>(&c, "override") != 0,
        inventory_back: rgba4(&c["inventoryBack"]),
        mouse_text_colour: num(&c, "mouseTextColor"),
        ess_scale: num(&c, "essScale"),
        g_fade: num(&c, "gFade"),
        disco: {
            let d: Vec<i32> = c["disco"].split(',').map(|x| x.parse().unwrap()).collect();
            [d[0], d[1], d[2]]
        },
        new_and_shiny_override: false,
        lit: None,
        do_glowing_mouse_item_draw: num::<i32>(&c, "doGlowingMouseItemDraw") != 0,
        owned_notification_projectiles: false,
        potion_delay: c["potionDelay"].split('/').next().unwrap().parse().unwrap(),
        potion_delay_time: c["potionDelay"].split('/').nth(1).unwrap().parse().unwrap(),
        mana_potion_delay: num(&c, "manaPotionDelay"),
        item_ticks: 0,
    };

    let mut batch = UiBatch::new();
    batch.begin(Blend::Alpha, SpriteSampler::Point, Some(Affine2::IDENTITY)).unwrap();
    let backgrounds = background_inputs(canon);
    for (k, &(pos, scale)) in backgrounds.iter().enumerate() {
        // the ten slots (context 13, slot k), then the selected overlay (context 36, slot selectedItem) when the section has it
        let (context, slot) = if k < 10 { (13, k) } else { (36, frame.selected_item as usize) };
        let (rec, color, count, animated) = items[slot];
        let light_alpha = (75.0f32 + 150.0f32 * scale) as i32;
        let draw = SlotDraw {
            link_point_id: -1,
            item: rec,
            color,
            context,
            slot: slot as i32,
            position: pos,
            light: [255, 255, 255, light_alpha as u8],
            scale,
            count,
            animated, pulse: 0, glow: Default::default() };
        draw_hotbar_slot(&mut batch, &assets, &fonts, &frame, &draw, &TextInput::default())
            .unwrap_or_else(|e| panic!("{state} call {k}: {e:?}"));
    }
    batch.end().unwrap();

    let mut got_lines = Vec::new();
    let mut pending = Vec::new();
    draw_lines(&batch, &assets, "DrawInterface_30_Hotbar", &mut got_lines, &mut pending);
    let got: Vec<String> = got_lines.into_iter().filter(|l| !l.starts_with("G ")).collect();

    // The vanilla section without the layer's own name text (MouseText) and the glyph lines.
    let want: Vec<String> = canon
        .lines()
        .filter(|l| !l.starts_with("X MouseText") && !l.starts_with("G "))
        .map(|l| l.to_string())
        .collect();

    let mut mismatches = Vec::new();
    for i in 0..want.len().max(got.len()) {
        let w = want.get(i).map(|s| s.as_str()).unwrap_or("<none>");
        let g = got.get(i).map(|s| s.as_str()).unwrap_or("<none>");
        if w != g {
            mismatches.push(format!("line {i}:\n  vanilla {w}\n  port    {g}"));
        }
    }
    let calls = want.iter().filter(|l| !l.starts_with('#') && !l.starts_with('B')).count();
    eprintln!("slots {state}: {} calls compared, {} mismatches", calls, mismatches.len());
    assert!(mismatches.is_empty(), "{state}: hotbar slot draw differs from vanilla:\n{}", mismatches.join("\n"));
}
