//! The settings button, control hints, info accessories and builder toggles check (plan 70, 8c2b part 2): `trs_ui::inworld`'s
//! `settings_button`, `control_hints`, `info_accessories` and `builder_toggles` on the fixture of the vanilla probe
//! (`UI_RECORD=1 UI_STATE=settingsinv|ctrlhint|ctrlhintspec|ctrlhintearly|infoall|infohide|infoinv|infocal|infoinvhover|builder|
//! builderfew|builderhover`, `csharp/spike/headless/DrawRecordProbe.cs`, `ProbeInWorld2Fixture`). Each layer's draw lines are
//! compared per call with the vanilla record (`tests/data/inworld2_<state>_<section>.txt`, made by `tools/ui-inworld-check.py` from
//! `reports/tmp-8/ui-<state>-a1/rec.jsonl`; the b1 run is cmp-equal). Every state's four layers are checked: a layer vanilla did not
//! draw is a header-only section. The fixture: screen 1152 x 864, UI scale 1, screen position (5900, 4400), mouse (300, 200) unless
//! the state moves it, the player at (6000, 4500) size 20 x 42, mouse text colour 230, `mH` 256, the map minimap on (style 1), icons
//! horizontal (the inventory layer's result), 8401 x 2401 tiles, world surface 300 and rock layer 400. Needs the game's install for the
//! fonts (skipped without it, as the other text tests).

mod common;

use trs_render::ui::{Affine2, UiBatch};
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::inworld::*;
use trs_ui::textdraw::TextFonts;

use common::{draw_lines, load_text_fonts};

fn assets() -> Assets {
    let mut a = Assets::new();
    a.add("Images/UI/Glyphs_0", 700, 84);
    for n in 0..13 {
        a.add(&format!("Images/UI/InfoIcon_{n}"), 14, 14);
    }
    a.add("Images/UI/InfoIcon_13", 18, 18);
    a.add("Images/UI/BuilderIcons", 160, 32);
    a.add("Images/UI/BlockReplace_0", 72, 22);
    a.add("Images/Extra_211", 104, 24);
    a
}

fn lines_of(b: &UiBatch, a: &Assets, label: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pending = Vec::new();
    draw_lines(b, a, label, &mut out, &mut pending);
    out
}

/// The vanilla section: its lines; an empty file is a layer vanilla did not draw (the port's section is its header only).
fn check(got_all: &[String], expected: &str, what: &str) {
    let got: Vec<String> = got_all.iter().filter(|l| !l.starts_with("G ")).cloned().collect();
    let exp: Vec<&str> = expected.lines().collect();
    if exp.is_empty() {
        assert_eq!(got.len(), 1, "{what}: vanilla drew nothing here; the port's section is its header only");
        return;
    }
    assert_eq!(got.len(), exp.len(), "{what}: line count");
    for (i, (g, e)) in got.iter().zip(exp.iter()).enumerate() {
        assert_eq!(g, e, "{what}: line {}", i + 1);
    }
}

fn s(v: &str) -> String {
    v.to_string()
}

fn labels() -> InfoLabels {
    let hover = [
        "Watch", "Weather Radio", "Fishing Power", "Compass", "Depth Meter", "Radar", "Tally Counter", "Moon Phase", "Moon Phase", "Stopwatch", "Metal Detector",
        "Lifeform Analyzer", "DPS Meter",
    ]
    .map(s);
    InfoLabels {
        time_am: s("AM"),
        time_pm: s("PM"),
        moon_phases: ["Full Moon", "Waning Gibbous", "Third Quarter", "Waning Crescent", "New Moon", "Waxing Crescent", "First Quarter", "Waxing Gibbous"].map(s),
        compass_east: s("{0}' East"),
        compass_center: s("Center"),
        compass_west: s("{0}' West"),
        depth: s("{0}'"),
        depth_level: s("Level"),
        layer_underworld: s("Underworld"),
        layer_caverns: s("Caverns"),
        layer_underground: s("Underground"),
        layer_space: s("Space"),
        layer_surface: s("Surface"),
        hover,
    }
}

fn builder_labels() -> BuilderLabels {
    BuilderLabels {
        ruler: [s("Ruler On"), s("Ruler Off")],
        mech_ruler: [s("Mechanical ruler on"), s("Mechanical ruler off")],
        actuation: [s("Actuation device on"), s("Actuation device off")],
        paint_sprayer: [s("Paint sprayer on"), s("Paint sprayer off")],
        wire_mode: [s("Mechanical Display: Forced"), s("Mechanical Display: Normal")],
        wire_names: [s("Red Wires"), s("Blue Wires"), s("Green Wires"), s("Yellow Wires"), s("Actuators")],
        wire_states: [s("Bright"), s("Classic"), s("Faded"), s("Hidden")],
        block_replacer: [s("Block swap on"), s("Block swap off")],
        torch_swapper: [s("Biome torch swap on"), s("Biome torch swap off")],
    }
}

struct State {
    name: &'static str,
    mouse: [i32; 2],
    inventory: bool,
    dead: bool,
    spectating: i32,
    can_death_spectate: bool,
    any_to_spectate: bool,
}

const STATES: [State; 12] = [
    State { name: "settingsinv", mouse: [300, 200], inventory: true, dead: false, spectating: -1, can_death_spectate: false, any_to_spectate: false },
    State { name: "ctrlhint", mouse: [300, 200], inventory: false, dead: true, spectating: -1, can_death_spectate: true, any_to_spectate: true },
    State { name: "ctrlhintspec", mouse: [300, 200], inventory: false, dead: false, spectating: 1, can_death_spectate: false, any_to_spectate: true },
    State { name: "ctrlhintearly", mouse: [300, 200], inventory: false, dead: true, spectating: -1, can_death_spectate: false, any_to_spectate: true },
    State { name: "infoall", mouse: [300, 200], inventory: false, dead: false, spectating: -1, can_death_spectate: false, any_to_spectate: false },
    State { name: "infohide", mouse: [300, 200], inventory: false, dead: false, spectating: -1, can_death_spectate: false, any_to_spectate: false },
    State { name: "infoinv", mouse: [300, 200], inventory: true, dead: false, spectating: -1, can_death_spectate: false, any_to_spectate: false },
    State { name: "infocal", mouse: [300, 200], inventory: false, dead: false, spectating: -1, can_death_spectate: false, any_to_spectate: false },
    State { name: "infoinvhover", mouse: [870, 360], inventory: true, dead: false, spectating: -1, can_death_spectate: false, any_to_spectate: false },
    State { name: "builder", mouse: [300, 200], inventory: true, dead: false, spectating: -1, can_death_spectate: false, any_to_spectate: false },
    State { name: "builderfew", mouse: [300, 200], inventory: true, dead: false, spectating: -1, can_death_spectate: false, any_to_spectate: false },
    State { name: "builderhover", mouse: [12, 78], inventory: true, dead: false, spectating: -1, can_death_spectate: false, any_to_spectate: false },
];

fn info_player(name: &str) -> InfoPlayer {
    let mut p = InfoPlayer { position: [6000.0, 4500.0], width: 20, height: 42, chest: -1, sign: -1, ..InfoPlayer::default() };
    if name.starts_with("info") {
        p.acc_watch = 3;
        p.acc_compass = 1;
        p.acc_depth_meter = 1;
        p.acc_calendar = true;
        p.acc_stopwatch = true;
        if name == "infoall" || name == "infohide" {
            p.acc_weather_radio = true;
            p.acc_fish_finder = true;
            p.acc_ore_finder = true;
            p.acc_critter_guide = true;
            p.acc_third_eye = true;
            p.acc_jar_of_souls = true;
            p.acc_dream_catcher = true;
        }
        if name == "infoinv" || name == "infoinvhover" {
            p.acc_fish_finder = true;
            p.hide_info[3] = true;
        }
        if name == "infohide" {
            p.hide_info[0] = true;
            p.hide_info[3] = true;
        }
        if name == "infocal" {
            p.acc_stopwatch = false;
            p.acc_compass = 0;
            p.acc_depth_meter = 0;
        }
    }
    p
}

/// The lines the snapshot cannot compute, as the vanilla record shows them (see the section note in `inworld.rs`).
fn other(num: usize) -> Option<InfoOther> {
    let o = |t: &str, dim: bool| Some(InfoOther { text: t.to_string(), dim, gold: false });
    match num {
        1 => o("Mostly Cloudy", false),
        2 => o("0 Fishing Power", false),
        5 => o("No enemies nearby", true),
        6 => o("Kill count unavailable", true),
        9 => o("0 mph", false),
        10 => o("No treasure nearby", true),
        11 => o("No rare creatures nearby", true),
        12 => o("N/A", true),
        _ => None,
    }
}

#[test]
fn settings_hints_info_and_builder_equal_vanilla_per_call() {
    let mut a = assets();
    let Some(fonts) = load_text_fonts(&mut a, "settings_hints_info_and_builder_equal_vanilla_per_call") else {
        return;
    };
    let fonts: &TextFonts = &fonts;
    let d = |st: &str, sec: &str| std::fs::read_to_string(format!("{}/tests/data/inworld2_{st}_{sec}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let matrix = Some(Affine2::scale(1.0));
    // The layer batch's sampler is the caller's Begin state. The probe records Point/Clamp for these layers, except the control
    // hint of the `ctrlhintspec` state (Linear/Clamp: the recorder shows the device's sampler, which depends on what the earlier
    // layers drew). The test takes the sampler from the vanilla section's `B` line, so the position, size, colour and order are
    // what it checks per call; the sampler per layer is the client's layer driver (8e).
    let new_batch = |expected: &str| {
        let linear = expected.lines().find(|l| l.starts_with("B ")).map_or(false, |l| l.split(' ').nth(2) == Some("Linear/Clamp"));
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, if linear { SpriteSampler::Linear } else { SpriteSampler::Point }, matrix).unwrap();
        b
    };
    let world = |name: &str| {
        let mut w = InfoWorld {
            time: 13500.0,
            day_time: true,
            moon_phase: 3,
            world_surface: 300.0,
            rock_layer: 400.0,
            max_tiles_x: 8401,
            max_tiles_y: 2401,
            ..InfoWorld::default()
        };
        if name == "infocal" {
            w.day_time = false;
            w.blood_moon = true;
            w.time = 6000.0;
        }
        w
    };
    for st in &STATES {
        // layer 28: info accessories
        let ui = InfoUi {
            screen_width: 1152,
            screen_height: 864,
            player_inventory: st.inventory,
            mouse_text_color: 230,
            map_style: 1,
            map_enabled: true,
            mouse: st.mouse,
            horizontal_icons: true,
            mh: 256,
            npcs_icons_per_column: 100,
            ..InfoUi::default()
        };
        let exp_info = d(st.name, "28_InfoAccs");
        let mut b = new_batch(&exp_info);
        let out = info_accessories(&mut b, &a, fonts, &info_player(st.name), &world(st.name), &ui, &labels(), &other).unwrap();
        b.end().unwrap();
        check(&lines_of(&b, &a, "DrawInterface_28_InfoAccs"), &exp_info, &format!("{} info", st.name));
        if st.name == "infoinvhover" {
            assert_eq!(out.hover_text.as_deref(), Some("Watch"));
            assert!(out.mouse_interface);
            assert_eq!(out.state, 1);
        }
        // layer 29: settings button
        let si = SettingsInput {
            ui_screen_width: 1152,
            ui_screen_height: 864,
            player_inventory: st.inventory,
            ingame_options_window: false,
            dead: st.dead,
            push_equipment_area_up: false,
            extra_accessory_slots: 0,
            mh: 256,
            mouse: st.mouse,
            mouse_interface: false,
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
            using_gamepad: false,
            text: "Settings",
            size_matcher: "Settings",
        };
        let exp_set = d(st.name, "29_SettingsButton");
        let mut sb = new_batch(&exp_set);
        let mut state = SettingsState::default();
        settings_button(&mut sb, fonts, &si, &mut state).unwrap();
        sb.end().unwrap();
        check(&lines_of(&sb, &a, "DrawInterface_29_SettingsButton"), &exp_set, &format!("{} settings", st.name));
        // layer 29B: control hints
        let hi = ControlHintInput {
            screen_width: 1152,
            screen_height: 864,
            spectating: st.spectating,
            can_death_spectate: st.can_death_spectate,
            any_to_spectate: st.any_to_spectate,
            drawing_player_chat: false,
            show_gamepad_hints: false,
            mouse_text_color: 230,
            hint: "Left/Right to spectate",
            hint_change_target: "Left/Right to change target. Jump to return",
        };
        let exp_hint = d(st.name, "29B_ControlHints");
        let mut hb = new_batch(&exp_hint);
        control_hints(&mut hb, fonts, &hi).unwrap();
        hb.end().unwrap();
        check(&lines_of(&hb, &a, "DrawInterface_29B_ControlHints"), &exp_hint, &format!("{} hints", st.name));
        // layer 31: builder toggles
        let all = st.name == "builder" || st.name == "builderhover";
        let gates = BuilderGates { info_acc_mech_show_wires: all, auto_paint: all, auto_actuator: all, unlocked_biome_torches: all };
        let status: [u8; 12] = if all { [0, 1, 0, 1, 1, 2, 3, 0, 1, 1, 1, 0] } else { [0; 12] };
        let ruler = st.name.starts_with("builder");
        let bi = BuilderUi { player_inventory: st.inventory, mouse: st.mouse, ..BuilderUi::default() };
        let exp_bld = d(st.name, "31_BuilderAccToggles");
        let mut bb = new_batch(&exp_bld);
        let bout = builder_toggles(&mut bb, &a, [10.0, 77.0], &status, ruler, ruler, &gates, -1, &bi, &builder_labels()).unwrap();
        bb.end().unwrap();
        check(&lines_of(&bb, &a, "DrawInterface_31_BuilderAccToggles"), &exp_bld, &format!("{} builder", st.name));
        if st.name == "builderhover" {
            assert!(bout.mouse_interface);
            assert_eq!(bout.state, 0);
            assert_eq!(bout.hover_text.as_deref(), Some("Mechanical Display: Normal"));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Plan 71, 9c4c2: the link-point records of the info icons, the builder toggles and the side icons, with hand values. The
// records are the C# `UILinkPointNavigator.SetPosition` arguments (before `* Main.UIScale`); `stored` is cs 479. The fonts are
// synthetic (no glyphs): the positions do not depend on the text, only on which icons are drawn.

fn synthetic_fonts() -> std::rc::Rc<TextFonts> {
    use std::collections::HashMap;
    let mut a = Assets::new();
    let glyph = a.add("Images/UI/Glyphs_0", 1, 1);
    let entries = (0..5)
        .map(|_| {
            let mut glyphs = HashMap::new();
            glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
            trs_ui::textdraw::FontEntry {
                font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' },
                pages: Vec::new(),
            }
        })
        .collect();
    TextFonts::new(entries, glyph, false)
}

/// Checks the records: the ids and the positions, and `stored` at UI scales 1.0, 1.5 and 2.0 (`position * scale`).
fn assert_points(got: &[trs_ui::link_points::LinkPointOut], want: &[(i32, [f32; 2])]) {
    assert_eq!(got.len(), want.len(), "records: {got:?}");
    for (g, (id, pos)) in got.iter().zip(want) {
        assert_eq!(g.id, *id, "records: {got:?}");
        for k in 0..2 {
            assert!((g.position[k] - pos[k]).abs() < 1e-3, "id {id}: {:?} want {pos:?}", g.position);
        }
        for scale in [1.0f32, 1.5, 2.0] {
            let s = g.stored(scale);
            for k in 0..2 {
                assert!((s[k] - pos[k] * scale).abs() < 1e-2, "id {id} at scale {scale}: {s:?}");
            }
        }
    }
}

fn info_ui(player_inventory: bool, horizontal_icons: bool) -> InfoUi {
    InfoUi {
        screen_width: 1152,
        screen_height: 864,
        player_inventory,
        mouse_text_color: 230,
        map_style: 1,
        map_enabled: true,
        horizontal_icons,
        mh: 256,
        npcs_icons_per_column: 100,
        ..InfoUi::default()
    }
}

fn info_with(watch: i32, compass: i32, hide_watch: bool) -> InfoPlayer {
    let mut p = InfoPlayer { position: [6000.0, 4500.0], width: 20, height: 42, chest: -1, sign: -1, acc_watch: watch, acc_compass: compass, ..InfoPlayer::default() };
    p.hide_info[0] = hide_watch;
    p
}

/// `GetInfoAccIconPosition` (Main.cs 48383): with the inventory closed, X = screenWidth - 280 = 872 and Y = -32 + 261 (the
/// map's offset, mapStyle 1 and enabled) = 229. The icon row is `vector2 = (X, Y + 74 + 22 * i + 52)` (cs 48264, screenHeight
/// >= 650), with `i` the loop index (48250 and the chain of 47828-48215), so the watch (i 0) is at y 355 and the compass (i 1) at
/// 377. The icons are 14 x 14 (`InfoIcon_0`, `InfoIcon_3`); the record is `vector2 + size * 0.75` (cs 48301): (872 + 10.5,
/// 355 + 10.5) = (882.5, 365.5). The ids are `1558 + num3 - 1` after `num3++` (cs 48253, 48301): 1558, 1559.
#[test]
fn info_icon_records_closed_inventory_at_three_ui_scales() {
    let a = assets();
    let fonts = synthetic_fonts();
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    let out = info_accessories(&mut b, &a, &fonts, &info_with(3, 1, false), &InfoWorld::default(), &info_ui(false, false), &labels(), &other).unwrap();
    b.end().unwrap();
    assert_points(&out.link_points, &[(1558, [882.5, 365.5]), (1559, [882.5, 387.5])]);
    assert_eq!(out.icon_count, 2, "INFOACCCOUNT = num3 (cs 48309)");
}

/// The inventory open with the horizontal icons (`ShouldDrawInfoIconsHorizontally`): X = 872 - 10 + 20 * drawn = 862 + 20 * drawn
/// (cs 48396), Y = 94 + 261 = 355 (cs 48397-48400), and `vector2 = (X, Y)` for the inventory (cs 48268). The watch (drawn 0) is at
/// (862, 355), the compass (drawn 1) at (882, 355); each record adds 10.5: (872.5, 365.5) and (892.5, 365.5).
#[test]
fn info_icon_records_open_inventory_horizontal_at_three_ui_scales() {
    let a = assets();
    let fonts = synthetic_fonts();
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    let out = info_accessories(&mut b, &a, &fonts, &info_with(3, 1, false), &InfoWorld::default(), &info_ui(true, true), &labels(), &other).unwrap();
    b.end().unwrap();
    assert_points(&out.link_points, &[(1558, [872.5, 365.5]), (1559, [892.5, 365.5])]);
}

/// A hidden accessory is not drawn (`!hideInfo[0] || playerInventory` is false, cs 47828), so the compass takes loop index 0:
/// y 229 + 74 + 0 + 52 = 355, and it is the first drawn icon (num3 0), id 1558, at (882.5, 365.5).
#[test]
fn info_icon_hidden_watch_moves_the_compass_up_one_row() {
    let a = assets();
    let fonts = synthetic_fonts();
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    let out = info_accessories(&mut b, &a, &fonts, &info_with(3, 1, true), &InfoWorld::default(), &info_ui(false, false), &labels(), &other).unwrap();
    b.end().unwrap();
    assert_points(&out.link_points, &[(1558, [882.5, 365.5])]);
    assert_eq!(out.icon_count, 1);
}

/// All builder toggles on (wires, ruler, grid, actuator, paint sprayer) and the torch swapper unlocked: total = 6 + 1 + 1 + 1 + 1 +
/// block replacer 1 + torch 1 = 12 (GetBuilderAccsCountToShow, cs 48687), so `flag` (pushSideToolsUp) is true. start.Y = 77 + 24 = 101
/// (cs 48449-48450). Ten toggles are drawn (cs 48452-48660, `num` 0-9): vector = (10, 101 + 24 * num - 24) = (10, 77 + 24 * num),
/// and the record is `vector + 14 * 0.15` = (12.1, 79.1 + 24 * num) with id `6000 + num + 1 + 1` (cs 48663 area). After the loop
/// the block replacer (cs 43420, pivot 0, pushed up: y 23; frame 24 x 22 of the 72 x 22 texture, so `size * 0.65` = (15.6, 14.3))
/// is record 6000 at (15.6, 37.3), and the torch swapper (cs 43460, y 47, frame 26 x 24 of the 104 x 24 texture) is 6001 at
/// (16.9, 62.6). BUILDERACCCOUNT = 12 (cs 48685).
#[test]
fn builder_records_all_on_at_three_ui_scales() {
    let a = assets();
    let gates = BuilderGates { info_acc_mech_show_wires: true, auto_paint: true, auto_actuator: true, unlocked_biome_torches: true };
    let bi = BuilderUi { player_inventory: true, ..BuilderUi::default() };
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    let out = builder_toggles(&mut b, &a, [10.0, 77.0], &[0; 12], true, true, &gates, -1, &bi, &builder_labels()).unwrap();
    b.end().unwrap();
    let mut want: Vec<(i32, [f32; 2])> = (0..10).map(|k| (6002 + k, [12.1, 79.1 + 24.0 * k as f32])).collect();
    want.push((6000, [15.6, 37.3]));
    want.push((6001, [16.9, 62.6]));
    assert_points(&out.link_points, &want);
    assert_eq!(out.icon_count, 12, "BUILDERACCCOUNT = num after the torch swapper (cs 48685)");
}

/// Only the ruler is on (total = 1 + the block replacer 1 = 2 < 10, `flag` false, no torch): the ruler is the first drawn toggle,
/// num 0, at (10, 77) and id 6000 + 0 + 1 + 0 = 6001, record (12.1, 79.1). The block replacer is pushed down (y 44): record 6000
/// at (15.6, 44 + 14.3) = (15.6, 58.3). The torch swapper is not unlocked, so nothing follows (BUILDERACCCOUNT = 2).
#[test]
fn builder_records_ruler_only_at_three_ui_scales() {
    let a = assets();
    let gates = BuilderGates::default();
    let bi = BuilderUi { player_inventory: true, ..BuilderUi::default() };
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    let out = builder_toggles(&mut b, &a, [10.0, 77.0], &[0; 12], true, false, &gates, -1, &bi, &builder_labels()).unwrap();
    b.end().unwrap();
    assert_points(&out.link_points, &[(6001, [12.1, 79.1]), (6000, [15.6, 58.3])]);
    assert_eq!(out.icon_count, 2);
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Plan 71, probe pass E3d (group 2): the link points of the builder toggles (6000+), the info icons (1558+), the inventory's
// stack button (301), sort button (302), the advisor card (1570) and the buff icons (9000+) at UI scales 1.0, 1.5 and 2.0. The
// cases are those of csharp/spike/headless/LinkPointScaleProbe4.cs (the same inputs; the buff cases on page 2). Ignored; run with
// `TRS_LINKPOINT_DUMP4=<file> cargo test --release --lib -p trs_ui --test inworld2 -- --ignored write_group2_linkpoint_dump`.
// The advisor card's inputs (num41 708 = 800 - 92, num42 463 = 174 + 6 * 56 * 0.85 truncated, + 4 for slots above 2) are the
// vanilla intermediates of the 800-wide case, not recomputed here.
// ---------------------------------------------------------------------------------------------------------------------------------

fn e3d_push(text: &mut String, scale: f32, case: &str, ids: &[i32], links: &[trs_ui::link_points::LinkPointOut]) {
    for &id in ids {
        match links.iter().find(|p| p.id == id) {
            Some(p) => {
                let q = p.stored(scale);
                text.push_str(&format!("[lp4] scale={scale} case={case} id={id} pos={},{}\n", q[0], q[1]));
            }
            None => text.push_str(&format!("[lp4] scale={scale} case={case} id={id} pos=unset\n")),
        }
    }
}

fn e3d_no_text(_: i32) -> Option<String> {
    None
}

fn e3d_not_melee(_: i32) -> bool {
    false
}

fn e3d_no_flags(_: i32) -> u8 {
    0
}

#[test]
#[ignore]
fn write_group2_linkpoint_dump() {
    use trs_ui::achievement_advisor::{inventory_link_point, AdvisorSlotIn};
    use trs_ui::equip_page_buffs::{draw_equip_page_buffs, EquipBuffsLayout, MAX_BUFFS};
    use trs_ui::inworld::{BarLabels, BarPlayer, BarsUi, InventorySortInput, InventorySortState};
    use trs_ui::link_points::LinkPointOut;
    use trs_ui::stack_to_chests::{stack_to_chests, StackToChestsInput, StackToChestsState, CHEST_STACK_TEXTURES};
    let Ok(path) = std::env::var("TRS_LINKPOINT_DUMP4") else { return };
    let mut a = assets();
    for t in 1..=8 {
        a.add(&format!("Images/Buff_{t}"), 32, 32);
    }
    // The chest stack buttons are the real 32 x 30 (Main.cs 42848-42849 read TextureAssets.ChestStack).
    for name in CHEST_STACK_TEXTURES {
        a.add(name, 32, 30);
    }
    trs_ui::inworld::add_inventory_sort_textures(&mut a);
    let fonts = synthetic_fonts();
    let builder_ids: Vec<i32> = (6000..6012).collect();
    let info_ids: Vec<i32> = (1558..1570).collect();
    let inv_ids: Vec<i32> = [301, 302, 1570].into_iter().chain(9000..9016).collect();
    let all_gates = BuilderGates { info_acc_mech_show_wires: true, auto_paint: true, auto_actuator: true, unlocked_biome_torches: true };
    let status_all: [u8; 12] = [0, 1, 0, 1, 1, 2, 3, 0, 1, 1, 1, 0];
    let bi = BuilderUi { player_inventory: true, mouse: [300, 200], ..BuilderUi::default() };
    let mut text = String::new();
    for scale in [1.0f32, 1.5, 2.0] {
        // builder_all and builder_ruler (cs 48663-48940 with the two side icons).
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let out = builder_toggles(&mut b, &a, [10.0, 77.0], &status_all, true, true, &all_gates, -1, &bi, &builder_labels()).unwrap();
        b.end().unwrap();
        e3d_push(&mut text, scale, "builder_all", &builder_ids, &out.link_points);
        text.push_str(&format!("[lp4] scale={scale} case=builder_all BUILDERACCCOUNT={} INFOACCCOUNT=0\n", out.icon_count));

        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let out = builder_toggles(&mut b, &a, [10.0, 77.0], &[0; 12], true, false, &BuilderGates::default(), -1, &bi, &builder_labels()).unwrap();
        b.end().unwrap();
        e3d_push(&mut text, scale, "builder_ruler", &builder_ids, &out.link_points);
        text.push_str(&format!("[lp4] scale={scale} case=builder_ruler BUILDERACCCOUNT={} INFOACCCOUNT=0\n", out.icon_count));

        // info_closed and info_open (cs 48048-48570).
        for (case, ui) in [("info_closed", info_ui(false, false)), ("info_open", info_ui(true, true))] {
            let mut b = UiBatch::new();
            b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
            let out = info_accessories(&mut b, &a, &fonts, &info_with(3, 1, false), &InfoWorld::default(), &ui, &labels(), &other).unwrap();
            b.end().unwrap();
            e3d_push(&mut text, scale, case, &info_ids, &out.link_points);
            text.push_str(&format!("[lp4] scale={scale} case={case} BUILDERACCCOUNT=0 INFOACCCOUNT={}\n", out.icon_count));
        }

        // inventory, buffs and advisor_narrow: the stack (301) and sort (302) buttons of DrawInventory, the buff block (9000+,
        // page 2 only) and the advisor card (1570, only when CanDrawAboveCoins is false).
        let sin = StackToChestsInput {
            mouse: [300, 200],
            mouse_left: false,
            mouse_left_release: false,
            mouse_right: false,
            mouse_right_release: false,
            ignore_mouse_interface: false,
            pending_actions: false,
            mouse_text: false,
            chest: -1,
            npc_shop: 0,
        };
        let sort_in = InventorySortInput { mouse: [300, 200], mouse_left: false, mouse_left_release: false, ignore_mouse_interface: false, pending_actions: false, mouse_text: false, chest: -1, npc_shop: 0 };
        let mut inv_links: Vec<LinkPointOut> = Vec::new();
        let mut sb = UiBatch::new();
        sb.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        if let Some(p) = stack_to_chests(&mut sb, &a, &mut StackToChestsState::default(), &sin).unwrap().link_point {
            inv_links.push(p);
        }
        if let Some(p) = inventory_sort_button(&mut sb, &a, &mut InventorySortState::default(), &sort_in).unwrap().link_point {
            inv_links.push(p);
        }
        sb.end().unwrap();
        e3d_push(&mut text, scale, "inventory", &inv_ids, &inv_links);
        text.push_str(&format!("[lp4] scale={scale} case=inventory BUILDERACCCOUNT=0 INFOACCCOUNT=0\n"));

        // buffs: the vanilla player (eight buffs in slots 0-7, types 1-8), page 2, 1152 x 864, map style 0, inventory_y 174.
        let mut buff_type = [0i32; MAX_BUFFS];
        for k in 0..8 {
            buff_type[k] = k as i32 + 1;
        }
        let player = BarPlayer {
            life: 100,
            life_max: 100,
            life_max2: 100,
            mana: 20,
            mana_max2: 20,
            ghost: false,
            dead: false,
            breath: 200,
            breath_max: 200,
            lava_time: 0,
            lava_max: 0,
            lava_wet: false,
            honey_wet: false,
            wet: false,
            top: [0.0, 0.0],
            gfx_off_y: 0.0,
            height: 42,
            buff_type,
            buff_time: [0; MAX_BUFFS],
        };
        let flags: &dyn Fn(i32) -> u8 = &e3d_no_flags;
        let ui_b = BarsUi {
            screen_width: 1152,
            screen_height: 864,
            screen_position: [0.0, 0.0],
            zoom: 1.0,
            ui_scale: 1.0,
            mouse_text_color: 255,
            cursor_scale: 1.0,
            mouse: [300, 200],
            player_inventory: true,
            ingame_options: false,
            in_fancy_ui: false,
            capture_active: false,
            in_game_ui_visible: true,
            using_gamepad: false,
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
            mouse_right: false,
            mouse_right_release: false,
            expert_mode: false,
            vampire_seed: false,
            buff_flags: flags,
        };
        let layout = EquipBuffsLayout { screen_width: 1152, screen_height: 864, map_style: 0, inventory_y: 174 };
        let labels_b = BarLabels { life: "Life:", mana: "Mana", days: "d", hours: "h", minutes: "m", seconds: "s" };
        let mut alpha = [0.4f32; MAX_BUFFS];
        let mut bb = UiBatch::new();
        bb.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let bout = draw_equip_page_buffs(&mut bb, &a, &fonts, &layout, &player, &ui_b, &mut alpha, &e3d_no_text, &labels_b, &e3d_not_melee).unwrap();
        bb.end().unwrap();
        let mut buff_links: Vec<LinkPointOut> = bout.link_points.clone();
        buff_links.extend(inv_links.iter().copied());
        e3d_push(&mut text, scale, "buffs", &inv_ids, &buff_links);
        text.push_str(&format!("[lp4] scale={scale} case=buffs BUILDERACCCOUNT=0 INFOACCCOUNT=0\n"));

        // advisor_narrow: the 800 x 600 screen, the card at the advisor's row (cs 42455), buffs off (page 0).
        let card = inventory_link_point(&AdvisorSlotIn { num41: 708, num42: 463, inventory_scale: 0.85, is_advisor_row: true, can_draw_above_coins: false });
        let mut adv_links: Vec<LinkPointOut> = inv_links.clone();
        adv_links.extend(card);
        e3d_push(&mut text, scale, "advisor_narrow", &inv_ids, &adv_links);
        text.push_str(&format!("[lp4] scale={scale} case=advisor_narrow BUILDERACCCOUNT=0 INFOACCCOUNT=0\n"));
    }
    std::fs::write(path, text).unwrap();
}
