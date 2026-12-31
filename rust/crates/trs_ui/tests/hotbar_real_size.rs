//! The hotbar layer with REAL sizes (plan 72, 10a.5 pass 4, gap 7): the same compare as `hotbar_layer.rs` (per call with the
//! vanilla records in `tests/data/hb_*`), with each texture at its install size (`Texture::from_xnb`). Skipped without the
//! install. Generated from `hotbar_layer.rs` (only the asset loop differs).

//! The hotbar layer and the lock icon, per call (plan 70, 8d1a2): `trs_ui::inworld::hotbar_layer` (vanilla `GUIHotbarDrawInner`,
//! Main.cs 44500-44566, layer 31 `DrawInterface_30_Hotbar`) and `draw_hotbar_lock_icon` (`DrawHotbarLockIcon`, Main.cs 43381-43412).
//!
//! Data: `tests/data/hb_<state>_u<scale>_{fixture,canon,assets}.txt`, made by `tools/ui-hotbar-check.py` from the vanilla probe runs
//! (`UI_RECORD=1 UI_STATE=<state> [UI_SCALE=<s>] DRAW_RECORD=... ` in `csharp/spike/headless/DrawRecordProbe.cs`, `ProbeHotbarFixture`
//! and `ProbeHotbarExtras`; run folders `reports/tmp-8/ui-<state>-<letter>`, a and b cmp-equal). The fixture's `[hb-...]` lines are the
//! layer's inputs; the canon's `F frame k` sections are the vanilla draws of each frame of the hotbar layer (frame 0 is the main loop's,
//! the others are `hotbarscale`'s eight extra frames, in which the client's `hotbarScale` carries from frame to frame), and `F lock` is the
//! lock icon. Every state is run through the port with the same batch as vanilla (the UI scale from the fixture), and each draw line
//! of the port equals vanilla's line for the same call, in order (glyph lines `G` are not compared; the name text `X MouseText` is).
//! Needs the game's install for the fonts (skipped without it, as the other text tests; TRS_REQUIRE_GPU=1 makes it required).

mod common;

use std::collections::HashMap;
use std::path::Path;

use terraria_rs::item_record::ItemRecord;
use trs_render::ui::{Affine2, UiBatch};
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::inworld::{draw_hotbar_lock_icon, hotbar_layer, HotbarInput, HotbarItem, HotbarState, LockIcon};
use trs_ui::slot::SlotFrame;
use trs_ui::textdraw::TextInput;

use common::{draw_lines, load_text_fonts};

/// `key=value` tokens of one fixture line (the value may contain `,`).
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

fn pair(v: &str) -> [i32; 2] {
    let p: Vec<i32> = v.split(',').map(|x| x.parse().expect("pair")).collect();
    [p[0], p[1]]
}

/// A `[hb-slot]` or `[hb-sel]` line: the fields before ` affix=` and the affix name (the rest of the line).
fn item_of(line: &str) -> HotbarItem {
    let (head, affix) = line.split_once(" affix=").expect("affix field");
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
    HotbarItem {
        item: rec,
        color: rgba4(&m["color"]),
        count: num(&m, "hotbarCount"),
        animated: num::<i32>(&m, "animated") != 0,
        affix_name: affix.to_string(),
    }
}

/// The `[hb-client]` line of the frame (the values the layer reads that do not change between frames).
struct Client {
    ui_scale: f32,
    hotbar: i32,
    mouse_text: u8,
    inv_back: [u8; 4],
    ess_scale: f32,
    g_fade: u8,
    disco: [i32; 3],
    do_glow: bool,
    mouse: [i32; 2],
    mouse_left: bool,
    hb_locked: bool,
    ignore_mouse: bool,
    control_torch: bool,
    channel: bool,
    block_mouse: bool,
    player_inventory: bool,
    ghost: bool,
    spectating: i32,
    potion_delay: i32,
    potion_delay_time: i32,
    mana_potion_delay: i32,
    fallback: String,
}

fn client_of(line: &str) -> Client {
    let (head, fallback) = line.split_once(" fallback=").expect("fallback field");
    let m = fields(head);
    let disco: Vec<i32> = m["disco"].split(',').map(|x| x.parse().unwrap()).collect();
    Client {
        ui_scale: num(&m, "uiScale"),
        hotbar: num(&m, "hotbar"),
        mouse_text: num(&m, "mouseText"),
        inv_back: rgba4(&m["invBack"]),
        ess_scale: num(&m, "essScale"),
        g_fade: num(&m, "gFade"),
        disco: [disco[0], disco[1], disco[2]],
        do_glow: num::<i32>(&m, "doGlow") != 0,
        mouse: pair(&m["mouse"]),
        mouse_left: num::<i32>(&m, "mouseLeft") != 0,
        hb_locked: num::<i32>(&m, "hbLocked") != 0,
        ignore_mouse: num::<i32>(&m, "ignoreMouse") != 0,
        control_torch: num::<i32>(&m, "controlTorch") != 0,
        channel: num::<i32>(&m, "channel") != 0,
        block_mouse: num::<i32>(&m, "blockMouse") != 0,
        player_inventory: num::<i32>(&m, "playerInventory") != 0,
        ghost: num::<i32>(&m, "ghost") != 0,
        spectating: num(&m, "spectating"),
        potion_delay: num(&m, "potionDelay"),
        potion_delay_time: num(&m, "potionDelayTime"),
        mana_potion_delay: num(&m, "manaPotionDelay"),
        fallback: fallback.to_string(),
    }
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

fn check_tag(dir: &Path, tag: &str) -> Result<usize, String> {
    let read = |suffix: &str| std::fs::read_to_string(dir.join(format!("{tag}_{suffix}.txt"))).map_err(|e| format!("{tag}_{suffix}: {e}"));
    let fixture = read("fixture")?;
    let canon = read("canon")?;
    let assets_text = read("assets")?;

    // The real-size variant: every texture of the fixture is added at its size read from the install (`Texture::from_xnb`), as
    // the client's bridge does. The fixture's own sizes are not used here (`hotbar_layer.rs` keeps them).
    let Ok(root) = trs_assets::AssetRoot::find() else {
        return Ok(0);
    };
    let mut assets = Assets::new();
    for line in assets_text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let name = f[0];
        let file = root.read(name).map_err(|e| format!("{name}: {e}"))?;
        let t = trs_assets::Texture::from_xnb(&file).map_err(|e| format!("{name}: {e}"))?;
        assets.add(name, t.width, t.height);
    }
    assets.add("Images/UI/Glyphs_0", 700, 84);
    let Some(fonts) = load_text_fonts(&mut assets, tag) else {
        return Ok(0);
    };

    let mut slots: Vec<HotbarItem> = Vec::new();
    let mut selected: Option<HotbarItem> = None;
    let mut client: Option<Client> = None;
    let mut frames: Vec<(i32, bool)> = Vec::new();
    let mut lock: Option<HashMap<String, String>> = None;
    for line in fixture.lines() {
        if let Some(rest) = line.strip_prefix("[hb-slot] ") {
            slots.push(item_of(rest));
        } else if let Some(rest) = line.strip_prefix("[hb-sel] ") {
            selected = Some(item_of(rest));
        } else if let Some(rest) = line.strip_prefix("[hb-client] ") {
            client = Some(client_of(rest));
        } else if let Some(rest) = line.strip_prefix("[hb-frame] ") {
            let m = fields(rest);
            frames.push((num(&m, "sel"), num::<i32>(&m, "override") != 0));
        } else if let Some(rest) = line.strip_prefix("[hb-lock] ") {
            lock = Some(fields(rest));
        }
    }
    let c = client.ok_or("no [hb-client] line")?;
    if slots.len() != 10 {
        return Err(format!("{} [hb-slot] lines, want 10", slots.len()));
    }
    let slot_array: [HotbarItem; 10] = slots.try_into().map_err(|_| "slot count".to_string())?;
    let scale_affine = Affine2::scale(c.ui_scale);

    let secs = sections(&canon);
    let mut state = HotbarState::default();
    let mut compared = 0usize;
    let mut mismatches: Vec<String> = Vec::new();

    // The hotbar layer, one batch per frame (vanilla draws the layer in its own Begin and End).
    let mut frame_no = 0usize;
    for (label, want) in &secs {
        if !label.starts_with("frame ") {
            continue;
        }
        let (sel, ov) = frames.get(frame_no).copied().ok_or(format!("no [hb-frame] for {label}"))?;
        frame_no += 1;
        let frame = SlotFrame {
            selected_item: sel,
            hotbar: c.hotbar,
            has_override: ov,
            inventory_back: c.inv_back,
            mouse_text_colour: c.mouse_text,
            ess_scale: c.ess_scale,
            g_fade: c.g_fade,
            disco: c.disco,
            new_and_shiny_override: false,
            lit: None,
            do_glowing_mouse_item_draw: c.do_glow,
            owned_notification_projectiles: false,
            potion_delay: c.potion_delay,
            potion_delay_time: c.potion_delay_time,
            mana_potion_delay: c.mana_potion_delay,
            item_ticks: 0,
        };
        let input = HotbarInput {
            player_inventory: c.player_inventory,
            ghost: c.ghost,
            spectating: c.spectating,
            slots: slot_array.clone(),
            selected: slots_selected(&slot_array, sel, selected.as_ref()),
            fallback_name: &c.fallback,
            mouse: c.mouse,
            mouse_left: c.mouse_left,
            hb_locked: c.hb_locked,
            ignore_mouse_interface: c.ignore_mouse,
            control_torch: c.control_torch,
            channel: c.channel,
            block_mouse: c.block_mouse,
        };
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, sampler_of(want), Some(scale_affine)).unwrap();
        hotbar_layer(&mut batch, &assets, &fonts, &TextInput::default(), &frame, &mut state, &input)
            .map_err(|e| format!("{label}: layer error {e:?}"))?;
        batch.end().unwrap();
        let mut got = Vec::new();
        let mut pending = Vec::new();
        draw_lines(&batch, &assets, "DrawInterface_30_Hotbar", &mut got, &mut pending);
        let got: Vec<String> = got.into_iter().filter(|l| !l.starts_with("G ") && !l.starts_with("# ")).collect();
        compare(label, &got, want, &mut mismatches, &mut compared);
    }

    // The lock icon (its own section in the record).
    if let Some(l) = lock.as_ref() {
        let icon = LockIcon {
            pivot: pair(&l["pivot"]),
            push_side_tools_up: num::<i32>(l, "push") != 0,
            hb_locked: num::<i32>(l, "hbLocked") != 0,
            mouse: pair(&l["mouse"]),
            mouse_left: num::<i32>(l, "mouseLeft") != 0,
            mouse_left_release: num::<i32>(l, "mouseLeftRelease") != 0,
            ignore_mouse_interface: num::<i32>(l, "ignoreMouse") != 0,
        };
        let want = secs.iter().find(|(label, _)| label == "lock").map(|(_, w)| w.clone()).ok_or("no F lock section")?;
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, sampler_of(&want), Some(scale_affine)).unwrap();
        let out = draw_hotbar_lock_icon(&mut batch, &assets, &icon).map_err(|e| format!("lock: {e:?}"))?;
        batch.end().unwrap();
        let mut got = Vec::new();
        let mut pending = Vec::new();
        draw_lines(&batch, &assets, "DrawHotbarLockIcon", &mut got, &mut pending);
        let got: Vec<String> = got.into_iter().filter(|l| !l.starts_with("G ") && !l.starts_with("# ")).collect();
        compare("lock", &got, &want, &mut mismatches, &mut compared);
        eprintln!("{tag} lock: mouse_interface={} mouse_text={:?} clicked={}", out.mouse_interface, out.mouse_text, out.clicked);
    }

    if mismatches.is_empty() {
        Ok(compared)
    } else {
        Err(format!("{} mismatching lines:\n{}", mismatches.len(), mismatches.join("\n")))
    }
}

/// The sampler of a section: the batch's sampler as vanilla's first `B` line names it. The layer does not own it: it is the
/// caller's batch (the record's sampler is the device state the caller sets), so the port's batch takes vanilla's.
fn sampler_of(section: &[String]) -> SpriteSampler {
    let b = section.iter().find(|l| l.starts_with("B ")).expect("a batch line");
    match b.split_whitespace().nth(2).expect("sampler") {
        "Point/Clamp" => SpriteSampler::Point,
        "Linear/Clamp" => SpriteSampler::Linear,
        "Anisotropic/Clamp" => SpriteSampler::Anisotropic,
        other => panic!("unknown sampler {other}"),
    }
}

/// The frame's selected item: the slot's record when the selected index is one of the ten, else the `[hb-sel]` line.
fn slots_selected(slots: &[HotbarItem; 10], sel: i32, from_line: Option<&HotbarItem>) -> Option<HotbarItem> {
    if (0..10).contains(&sel) {
        return Some(slots[sel as usize].clone());
    }
    from_line.cloned()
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

#[test]
fn hotbar_layer_and_lock_icon_equal_vanilla_per_call() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let mut tags: Vec<String> = std::fs::read_dir(&dir)
        .expect("tests/data")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.starts_with("hb_") && n.ends_with("_fixture.txt"))
        .map(|n| n.trim_end_matches("_fixture.txt").to_string())
        .collect();
    tags.sort();
    assert!(!tags.is_empty(), "no hb_* data files");
    let mut total = 0usize;
    let mut failures = Vec::new();
    for tag in &tags {
        match check_tag(&dir, tag) {
            Ok(n) => {
                total += n;
                eprintln!("hotbar {tag}: {n} calls compared");
            }
            Err(e) => failures.push(format!("{tag}: {e}")),
        }
    }
    eprintln!("hotbar layer: {} states, {} calls compared, {} failing", tags.len(), total, failures.len());
    assert!(failures.is_empty(), "hotbar layer differs from vanilla:\n{}", failures.join("\n"));
}
