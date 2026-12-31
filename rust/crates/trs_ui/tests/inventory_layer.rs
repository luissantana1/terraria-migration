//! The inventory grid, the ammo row and the trash slot, per call (plan 70, 8d1b1): `trs_ui::inworld::inventory_grid`,
//! `inventory_ammo` and `inventory_trash` (vanilla `DrawInventory`'s grid, Main.cs 41905-41926, its ammo row 42652-42672, and
//! `DrawTrashItemSlot` 43251-43268), drawn through `slot::draw_inventory_slot` (`ItemSlot.Draw` contexts 0, 2 and 6).
//!
//! Data: `tests/data/inv_<state>_{fixture,canon,assets}.txt`, made by `tools/ui-inventory-check.py` from the vanilla probe runs
//! (`UI_RECORD=1 UI_STATE=<state>` in `csharp/spike/headless/DrawRecordProbe.cs`, `ProbeInvFixture` and `ProbeInvExtras`; run
//! folders `reports/tmp-8d1b1-inv/ui-<state>-<letter>`, a1 and b1 cmp-equal). The fixture's `[inv-...]` lines are the inputs; the
//! canon's `F <section>` blocks are the vanilla draws of each section. Each draw line of the port equals vanilla's line for the
//! same call, in order (glyph lines `G` are not compared, the stack and hotkey text lines `X` are).
//! Needs the game's install for the fonts (skipped without it, as the other text tests; TRS_REQUIRE_GPU=1 makes it required).
//!
//! The fixture is checked for the named gaps of `slot::draw_inventory_slot`: no glow time set, no pulse active, no carried item,
//! and the selected slot is 0 (the probe's default; the hotkey lines of slot 0 are the selected style, so a change would show).

mod common;

use std::collections::HashMap;
use std::path::Path;

use terraria_rs::item_record::ItemRecord;
use trs_render::ui::{Affine2, UiBatch};
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::inworld::{inventory_ammo, inventory_grid, inventory_trash};
use trs_ui::slot::{InvItem, SlotFrame};
use trs_ui::textdraw::TextInput;

use common::{draw_lines, load_text_fonts};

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

/// An `[inv-slot] <list> k=<n> ...` line: the fields before ` affix=` and the affix name (the rest of the line).
fn item_of(line: &str) -> InvItem {
    let (head, _affix) = line.split_once(" affix=").expect("affix field");
    let m = fields(head);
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
    rec.rare = num(&m, "rare");
    rec.expert = num::<u8>(&m, "expert");
    InvItem { item: rec, color: rgba4(&m["color"]), animated: num::<i32>(&m, "animated") != 0 }
}

/// The canonical sections: `(label, lines)` for each `F <label>` line, with the G glyph lines dropped.
fn sections(canon: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in canon.lines() {
        if let Some(label) = line.strip_prefix("F ") {
            out.push((label.to_string(), Vec::new()));
        } else if !line.starts_with("G ") {
            out.last_mut().expect("a section header first").1.push(line.to_string());
        }
    }
    out
}

/// The sampler of a section: the batch's sampler as vanilla's first `B` line names it (the caller's batch, as in the hotbar test).
fn sampler_of(section: &[String]) -> SpriteSampler {
    let b = section.iter().find(|l| l.starts_with("B ")).expect("a batch line");
    match b.split_whitespace().nth(2).expect("sampler") {
        "Point/Clamp" => SpriteSampler::Point,
        "Linear/Clamp" => SpriteSampler::Linear,
        "Anisotropic/Clamp" => SpriteSampler::Anisotropic,
        other => panic!("unknown sampler {other}"),
    }
}

fn compare(label: &str, got: &[String], want: &[String], mismatches: &mut Vec<String>, compared: &mut usize) {
    for i in 0..want.len().max(got.len()) {
        let w = want.get(i).map(|s| s.as_str()).unwrap_or("<none>");
        let g = got.get(i).map(|s| s.as_str()).unwrap_or("<none>");
        if w != g {
            mismatches.push(format!("{label} line {i}:\n  vanilla {w}\n  port    {g}"));
        }
    }
    *compared += want.iter().filter(|l| !l.starts_with('B')).count();
}

fn check_tag(dir: &Path, tag: &str) -> Result<usize, String> {
    let read = |suffix: &str| std::fs::read_to_string(dir.join(format!("{tag}_{suffix}.txt"))).map_err(|e| format!("{tag}_{suffix}: {e}"));
    let fixture = read("fixture")?;
    let canon = read("canon")?;
    let assets_text = read("assets")?;

    let mut assets = Assets::new();
    for line in assets_text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        assets.add(f[0], f[1].parse().unwrap(), f[2].parse().unwrap());
    }
    assets.add("Images/UI/Glyphs_0", 700, 84);
    let Some(fonts) = load_text_fonts(&mut assets, tag) else {
        return Ok(0);
    };

    let mut grid: Vec<InvItem> = Vec::new();
    let mut ammo: Vec<InvItem> = Vec::new();
    let mut trash: Option<InvItem> = None;
    let mut draw: Option<HashMap<String, String>> = None;
    for line in fixture.lines() {
        if let Some(rest) = line.strip_prefix("[inv-slot] grid ") {
            grid.push(item_of(rest));
        } else if let Some(rest) = line.strip_prefix("[inv-slot] ammo ") {
            ammo.push(item_of(rest));
        } else if let Some(rest) = line.strip_prefix("[inv-slot] trash ") {
            trash = Some(item_of(rest));
        } else if let Some(rest) = line.strip_prefix("[inv-draw] ") {
            draw = Some(fields(rest));
        }
    }
    let d = draw.ok_or("no [inv-draw] line")?;
    // The named gaps (slot.rs): no glow, no pulse, no carried item, and the probe's selected slot 0 (not in the frame).
    if num::<i32>(&d, "mouseItemAir") != 1 {
        return Err("a carried item is in the fixture (8d1c): not ported".into());
    }
    let frame = SlotFrame {
        selected_item: 0,
        hotbar: 0,
        has_override: false,
        inventory_back: rgba4(&d["inventoryBack"]),
        mouse_text_colour: num(&d, "mouseTextColor"),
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
    };
    let chest = num::<i32>(&d, "chestOrShopVisible") != 0;
    let scale_affine = Affine2::scale(1.0);

    let secs = sections(&canon);
    let mut coin = trs_ui::coin::CoinSlotState::default();
    let mut compared = 0usize;
    let mut mismatches: Vec<String> = Vec::new();
    for (label, want) in &secs {
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, sampler_of(want), Some(scale_affine)).unwrap();
        let text = TextInput::default();
        match label.as_str() {
            "DrawInventoryGrid" => {
                if grid.len() != 50 {
                    return Err(format!("{} [inv-slot] grid lines, want 50", grid.len()));
                }
                inventory_grid(&mut batch, &assets, &fonts, &text, &frame, &grid, &mut coin, None).map_err(|e| format!("{label}: {e:?}"))?;
            }
            "DrawInventoryAmmo" => {
                let a: [InvItem; 4] = ammo.clone().try_into().map_err(|_| "ammo count: want 4".to_string())?;
                inventory_ammo(&mut batch, &assets, &fonts, &text, &frame, &a, &mut coin).map_err(|e| format!("{label}: {e:?}"))?;
            }
            "DrawTrashItemSlot" => {
                let t = trash.ok_or("no [inv-slot] trash line")?;
                inventory_trash(&mut batch, &assets, &fonts, &text, &frame, t, [0, 0], chest, &mut coin).map_err(|e| format!("{label}: {e:?}"))?;
            }
            other => return Err(format!("unknown section {other}")),
        }
        batch.end().unwrap();
        let mut got = Vec::new();
        let mut pending = Vec::new();
        draw_lines(&batch, &assets, label, &mut got, &mut pending);
        let got: Vec<String> = got.into_iter().filter(|l| !l.starts_with("G ") && !l.starts_with("# ")).collect();
        compare(label, &got, want, &mut mismatches, &mut compared);
    }
    if mismatches.is_empty() {
        Ok(compared)
    } else {
        Err(format!("{} mismatching lines:\n{}", mismatches.len(), mismatches.join("\n")))
    }
}

#[test]
fn inventory_grid_ammo_and_trash_equal_vanilla_per_call() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let mut tags: Vec<String> = std::fs::read_dir(&dir)
        .expect("tests/data")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.starts_with("inv_") && n.ends_with("_fixture.txt"))
        .map(|n| n.trim_end_matches("_fixture.txt").to_string())
        .collect();
    tags.sort();
    assert!(!tags.is_empty(), "no inv_* data files");
    let mut total = 0usize;
    let mut failures = Vec::new();
    for tag in &tags {
        match check_tag(&dir, tag) {
            Ok(n) => {
                total += n;
                eprintln!("inventory {tag}: {n} calls compared");
            }
            Err(e) => failures.push(format!("{tag}: {e}")),
        }
    }
    eprintln!("inventory layer: {} states, {} calls compared, {} failing", tags.len(), total, failures.len());
    assert!(failures.is_empty(), "inventory layer differs from vanilla:\n{}", failures.join("\n"));
}
