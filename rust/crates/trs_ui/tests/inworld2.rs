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
