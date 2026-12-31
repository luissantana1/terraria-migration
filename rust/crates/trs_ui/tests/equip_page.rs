//! The equipment pages, per call (plan 70, 8d1b2): `trs_ui::equip::equip_page0` (EquipPage 0, Main.cs 42257-42411) and
//! `equip_page2` (EquipPage 2, Main.cs 42059-42177), with the loadout colours, the loadout shares and the hide icons.
//!
//! Data: `tests/data/eq_<state>_{fixture,canon,assets}.txt`, made by `tools/ui-equip-check.py` from the vanilla probe runs
//! (`UI_RECORD=1 UI_STATE=<state>` in `csharp/spike/headless/DrawRecordProbe.cs`, `ProbeEquipFixture` and `ProbeEquipExtras`; run
//! folders `reports/tmp-8d1b2/ui-<state>-<letter>`, letters a and b cmp-equal on the draw records). The fixture's `[eq-...]` lines are
//! the inputs; the canon's `F <section>` blocks are the vanilla draws of each section. Each draw line of the port equals vanilla's line
//! for the same call, in order (glyph lines are not compared, the stack text and the rest are).
//! The fixture is checked for the named gaps (`trs_ui::equip`): the map push 0. The super cart (v47, decision 32) is in the
//! fixture: states `eqcartu` (unlocked, enabled) and `eqcartd` (unlocked, disabled). The carried item (8d1c part B1): states
//! `eqcarryarmor`, `eqcarryacc`, `eqcarrydye`, `eqcarryvanity`, `eqcarrymount` (context 17), `eqcarrypet` (context 19), both pages in one
//! run. The carried states also check the layer 38 section (`DrawInterface_38_MouseCarriedObject`, the carried item at the cursor, 8d1c
//! part 1): the cursor and `cursorScale` are the `[eq-cursor]` line.

mod common;

use std::collections::HashMap;
use std::path::Path;

use terraria_rs::item_record::ItemRecord;
use trs_render::ui::{Affine2, UiBatch};
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::equip::{equip_page0, equip_page2, misc_icon_hover, EquipFrame, EquipLayout, EquipTables, HoverName, LoadoutRows};
use trs_ui::slot::{draw_carried_item, InvItem, SlotFrame};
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

/// An `[eq-slot] <tag> k=<n> ...` line (the fields before ` affix=`).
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
    rec.expert_only = num::<u8>(&m, "expertOnly");
    rec.accessory = num::<u8>(&m, "accessory");
    rec.vanity = num::<u8>(&m, "vanity");
    rec.head_slot = num(&m, "headSlot");
    rec.body_slot = num(&m, "bodySlot");
    rec.leg_slot = num(&m, "legSlot");
    rec.wing_slot = num(&m, "wingSlot");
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

/// The sampler of a section: the batch's sampler as vanilla's first `B` line names it.
fn sampler_of(section: &[String]) -> SpriteSampler {
    // A section with no draws (layer 38 with an air carried item) has no batch line: any sampler, nothing is drawn.
    let Some(b) = section.iter().find(|l| l.starts_with("B ")) else {
        return SpriteSampler::Linear;
    };
    match b.split_whitespace().nth(2).expect("sampler") {
        "Point/Clamp" => SpriteSampler::Point,
        "Linear/Clamp" => SpriteSampler::Linear,
        // The carried-item states' batch is recorded as `null` (the SpriteBatch default is LinearClamp when Begin gets no sampler).
        // Only the sampler of the batch is affected; the compared draw lines do not carry it (8d1c named gap: check on the play test).
        "null" => SpriteSampler::Linear,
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
    // The carried item's icon centre reads the size of Images/Inventory_Back (layer 38 draws no background, so the record does not
    // name it: 52 by 52, as the record's background draws of the same texture).
    if !assets_text.lines().any(|l| l.starts_with("Images/Inventory_Back ")) {
        assets.add("Images/Inventory_Back", 52, 52);
    }
    let Some(fonts) = load_text_fonts(&mut assets, tag) else {
        return Ok(0);
    };

    let mut armor: Vec<InvItem> = Vec::new();
    let mut dye: Vec<InvItem> = Vec::new();
    let mut misc: Vec<InvItem> = Vec::new();
    let mut misc_dye: Vec<InvItem> = Vec::new();
    let mut loadout_armor: [Vec<InvItem>; 3] = Default::default();
    let mut loadout_dye: [Vec<InvItem>; 3] = Default::default();
    let mut draw: Option<HashMap<String, String>> = None;
    let mut cursor: Option<HashMap<String, String>> = None;
    let mut carried: Option<InvItem> = None;
    for line in fixture.lines() {
        if let Some(rest) = line.strip_prefix("[eq-carried] ") {
            // The carried item's mount and buff ids (the probe appends them: the slot rows do not carry them).
            let mut item = item_of(rest);
            let m = fields(rest);
            item.item.mount_type = num(&m, "mountType");
            item.item.buff_type = num(&m, "buffType");
            carried = Some(item);
        } else if let Some(rest) = line.strip_prefix("[eq-slot] armor ") {
            armor.push(item_of(rest));
        } else if let Some(rest) = line.strip_prefix("[eq-slot] dye ") {
            dye.push(item_of(rest));
        } else if let Some(rest) = line.strip_prefix("[eq-slot] miscdye ") {
            misc_dye.push(item_of(rest));
        } else if let Some(rest) = line.strip_prefix("[eq-slot] misc ") {
            misc.push(item_of(rest));
        } else if let Some(rest) = line.strip_prefix("[eq-slot] loadout") {
            let (l, rest) = rest.split_once('-').ok_or("loadout row")?;
            let l: usize = l.parse().map_err(|_| "loadout index")?;
            if let Some(rest) = rest.strip_prefix("armor ") {
                loadout_armor[l].push(item_of(rest));
            } else if let Some(rest) = rest.strip_prefix("dye ") {
                loadout_dye[l].push(item_of(rest));
            }
        } else if let Some(rest) = line.strip_prefix("[eq-cursor] ") {
            cursor = Some(fields(rest));
        } else if let Some(rest) = line.strip_prefix("[eq-client] ") {
            draw = Some(fields(rest));
        }
    }
    let d = draw.ok_or("no [eq-client] line")?;
    // The cursor (8d1c part 1): the layer 38 draw's position and `Main.cursorScale` (a client value, decision 22).
    // The states without a carried item (eqloadout*, eqhide, eqflash, eqmisc, eqmischide, eqcartu, eqcartd) were recorded before the
    // cursor line existed; they have no layer 38 section, so the cursor is not read for them.
    let (cursor_at, cursor_scale): ([f32; 2], f32) = match &cursor {
        Some(c) => ([num(c, "mouseX"), num(c, "mouseY")], num(c, "cursorScale")),
        None if carried.is_none() => ([0.0, 0.0], 0.0),
        None => return Err("a carried item without the [eq-cursor] line".into()),
    };
    let cursor_at_frame: [i32; 2] = [cursor_at[0] as i32, cursor_at[1] as i32];
    // The carried item is in the fixture as `[eq-carried]` exactly when `mouseItemAir` is 0 (decision F).
    if (num::<i32>(&d, "mouseItemAir") == 0) != carried.is_some() {
        return Err("the carried item line and mouseItemAir disagree".into());
    }
    if num::<i32>(&d, "mH") != 0 {
        return Err("the map push is not 0: the map layer (8f) is not ported".into());
    }
    if armor.len() != 20 || dye.len() != 10 || misc.len() != 5 || misc_dye.len() != 5 {
        return Err("fixture row counts".into());
    }
    let tables = EquipTables {
        armor,
        dye,
        misc,
        misc_dye,
        loadouts: [0, 1, 2].map(|l| LoadoutRows { armor: loadout_armor[l].clone(), dye: loadout_dye[l].clone() }),
    };
    let frame = EquipFrame {
        slot: SlotFrame {
            selected_item: 0,
            hotbar: 0,
            has_override: false,
            inventory_back: rgba4(&d["inventoryBack"]),
            mouse_text_colour: num(&d, "mouseTextColor"),
            ess_scale: num(&d, "essScale"),
            g_fade: num(&d, "gFade"),
            disco: [255, 0, 0],
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: false,
            owned_notification_projectiles: false,
            potion_delay: 0,
            potion_delay_time: 1,
            mana_potion_delay: 0,
            item_ticks: 0,
        },
        loadout_index: num(&d, "currentLoadout"),
        extra_accessory: num::<i32>(&d, "extraAccessory") != 0,
        expert_mode: num::<i32>(&d, "expertMode") != 0,
        master_mode: num::<i32>(&d, "masterMode") != 0,
        hide_visible_accessory: std::array::from_fn(|k| num::<u32>(&d, "hideVisible") & (1 << k) != 0),
        hide_misc: std::array::from_fn(|k| num::<u32>(&d, "hideMisc") & (1 << k) != 0),
        time_for_visual_effects: num(&d, "timeForVisualEffects"),
        loadout_change_time: num(&d, "lastLoadoutChange"),
        flashy: num::<i32>(&d, "flashy") != 0,
        unlocked_super_cart: num::<i32>(&d, "unlockedSuperCart") != 0,
        enabled_super_cart: num::<i32>(&d, "enabledSuperCart") != 0,
        carried,
        cursor: cursor_at_frame,
        ignore_mouse_interface: false,
    };
    let layout = EquipLayout::new(num(&d, "screenWidth"));
    let text = TextInput::default();
    // The hover of the icons (8d1c part 2): vanilla's `hoverItemName` key and `mouseInterface` after the layers (the probe's `[eq-hover]`
    // line, read only for the states that record it).
    let hover_want: Option<(String, i32)> = fixture.lines().find_map(|l| l.strip_prefix("[eq-hover] ")).map(|rest| {
        let m = fields(rest);
        (m["name"].clone(), num(&m, "mouseInterface"))
    });
    let hover_got = misc_icon_hover(&frame, &assets, layout);
    if let Some((name, mi)) = &hover_want {
        let key = match hover_got.name {
            Some(HoverName::Inter(i)) => format!("inter:{i}"),
            Some(HoverName::GameUi(k)) => format!("gameui:{k}"),
            None => "none".to_string(),
        };
        if key != *name || (hover_got.mouse_interface as i32) != *mi {
            return Err(format!("hover: vanilla name {name} mouseInterface {mi}, port name {key} mouseInterface {}", hover_got.mouse_interface as i32));
        }
    }

    // The layer 38 batch (the carried item at the cursor) is recorded with the sampler `null`: vanilla's own call
    // `SpriteBatch.Begin(Immediate, null, ...)` (Main.cs 46127), not a recorder gap. A null sampler is XNA's LinearClamp, so the
    // token is read as Linear/Clamp here (8d1c named gap 4, closed in 8d1c part 1).
    let canon = if canon.contains(" null ") { canon.replace(" null ", " Linear/Clamp ") } else { canon };
    let secs = sections(&canon);
    let mut compared = 0usize;
    let mut mismatches: Vec<String> = Vec::new();
    for (label, want) in &secs {
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, sampler_of(want), Some(Affine2::scale(1.0))).unwrap();
        match label.as_str() {
            "DrawEquipArmour" => equip_page0(&mut batch, &assets, &fonts, &frame, &tables, layout, &text).map_err(|e| format!("{label}: {e:?}"))?,
            "DrawEquipMisc" => equip_page2(&mut batch, &assets, &fonts, &frame, &tables, layout, &text).map_err(|e| format!("{label}: {e:?}"))?,
            "DrawInterface_38_MouseCarriedObject" => {
                // Glow 0 (no crafting glow in the fixture; CraftingEffects is not ported) and flashy as the record's client line.
                // An air carried item draws nothing (vanilla's `else` branch of layer 38 is not in this section).
                if let Some(carried_item) = frame.carried.as_ref() {
                    draw_carried_item(&mut batch, &assets, &fonts, &frame.slot, carried_item, cursor_at, cursor_scale, 0.0, frame.flashy, &text)
                        .map_err(|e| format!("{label}: {e:?}"))?;
                }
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
fn equipment_pages_and_loadout_colours_equal_vanilla_per_call() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let mut tags: Vec<String> = std::fs::read_dir(&dir)
        .expect("tests/data")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.starts_with("eq_") && n.ends_with("_fixture.txt"))
        .map(|n| n.trim_end_matches("_fixture.txt").to_string())
        .collect();
    tags.sort();
    assert!(!tags.is_empty(), "no eq_* data files");
    let mut total = 0usize;
    let mut failures = Vec::new();
    for tag in &tags {
        match check_tag(&dir, tag) {
            Ok(n) => {
                total += n;
                eprintln!("equipment {tag}: {n} calls compared");
            }
            Err(e) => failures.push(format!("{tag}: {e}")),
        }
    }
    eprintln!("equipment pages: {} states, {} calls compared, {} failing", tags.len(), total, failures.len());
    assert!(failures.is_empty(), "equipment pages differ from vanilla:\n{}", failures.join("\n"));
}
