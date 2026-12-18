//! The resource bars check with REAL sizes (plan 72, 10a.5 part 3): the same compare as `bars.rs`, but every texture of the
//! fixture is added at its size read from the install (`Texture::from_xnb`), as the client's bridge does. Generated from `bars.rs`
//! (the lines below); the fixture's own compare is `bars.rs`.
//!
//! The original notes follow. The resource bars check (plan 70, 8c2a part 1): `trs_ui::inworld`'s bars (`resource_set_draw`, `breath_bubbles`, `buffs`)
//! on the fixture of the vanilla probe (`UI_RECORD=1 UI_STATE=barsclassic|barsfancy|barsfancytext|barshorizontal|
//! barshorizontaltext|barshorizontalfull|breath|lava|buffs`, `csharp/spike/headless/DrawRecordProbe.cs`, `ProbeBarsFixture`).
//! Each section's draw lines are compared per call with the vanilla record (`tests/data/bars_<state>_<section>.txt`, made by
//! `tools/ui-inworld-check.py` from `reports/tmp-8/ui-<state>-a/rec.jsonl`). The fixture: screen 1152 x 864, screen position
//! (5900, 4400), mouse (300, 200), zoom 1, the player's top (6010, 4500) with height 42, life 317/420/440, mana 130/200, buffs
//! 1, 3, 26, 28 with the probe's times, the client's buff alpha at its first frame (0), cursor scale 0.98 and the mouse text
//! colour 230. Needs the game's install for the fonts (skipped without it, as the other text tests).

mod common;

use trs_render::ui::UiBatch;
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::inworld::{breath_bubbles, buffs, resource_set_draw, BarLabels, BarPlayer, BarsUi, ResourceSet};
use trs_ui::textdraw::TextFonts;
use trs_render::ui::Affine2;

use common::{draw_lines, load_text_fonts};

/// The fixture's names, with each texture's size read from the install (not the fixture's literal sizes).
const NAMES: [&str; 24] = [
    "Images/UI/Glyphs_0",
    "Images/Bubble",
    "Images/Flame",
    "Images/Heart2",
    "Images/Heart",
    "Images/Mana",
    "Images/UI/PlayerResourceSets/FancyClassic/Heart_Fill",
    "Images/UI/PlayerResourceSets/FancyClassic/Heart_Fill_B",
    "Images/UI/PlayerResourceSets/FancyClassic/Heart_Left",
    "Images/UI/PlayerResourceSets/FancyClassic/Heart_Middle",
    "Images/UI/PlayerResourceSets/FancyClassic/Heart_Right",
    "Images/UI/PlayerResourceSets/FancyClassic/Heart_Right_Fancy",
    "Images/UI/PlayerResourceSets/FancyClassic/Star_A",
    "Images/UI/PlayerResourceSets/FancyClassic/Star_B",
    "Images/UI/PlayerResourceSets/FancyClassic/Star_C",
    "Images/UI/PlayerResourceSets/FancyClassic/Star_Fill",
    "Images/UI/PlayerResourceSets/HorizontalBars/HP_Fill",
    "Images/UI/PlayerResourceSets/HorizontalBars/HP_Fill_Honey",
    "Images/UI/PlayerResourceSets/HorizontalBars/HP_Panel_Middle",
    "Images/UI/PlayerResourceSets/HorizontalBars/HP_Panel_Right",
    "Images/UI/PlayerResourceSets/HorizontalBars/MP_Fill",
    "Images/UI/PlayerResourceSets/HorizontalBars/MP_Panel_Middle",
    "Images/UI/PlayerResourceSets/HorizontalBars/MP_Panel_Right",
    "Images/UI/PlayerResourceSets/HorizontalBars/Panel_Left",
];

fn assets() -> Option<Assets> {
    let root = trs_assets::AssetRoot::find().ok()?;
    let mut a = Assets::new();
    let mut all: Vec<String> = NAMES.iter().map(|s| s.to_string()).collect();
    // The buff icons of the fixture (`Images/Buff_{n}`, bars.rs `assets`), read the same way.
    all.extend([1, 3, 26, 28].iter().map(|n| format!("Images/Buff_{n}")));
    for name in all {
        let file = root.read(&name).unwrap_or_else(|e| panic!("{name}: {e}"));
        let t = trs_assets::Texture::from_xnb(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
        a.add(&name, t.width, t.height);
    }
    Some(a)
}

/// The probe's player: `ProbeBarsFixture` (life 317/420/440, mana 130/200, breath, lava, buffs 1, 3, 26, 28).
fn player(state: &str) -> BarPlayer {
    let mut buff_type = [0; 44];
    let mut buff_time = [0; 44];
    for (k, (t, tm)) in [(1, 7200), (3, 5400), (26, 600), (28, 150)].into_iter().enumerate() {
        buff_type[k] = t;
        buff_time[k] = tm;
    }
    let (breath, lava_time, lava_max, lava_wet) = match state {
        "breath" => (60, 0, 0, false),
        "lava" => (200, 250, 600, true),
        _ => (200, 0, 0, false),
    };
    BarPlayer {
        life: 317,
        life_max: 420,
        life_max2: 440,
        mana: 130,
        mana_max2: 200,
        ghost: false,
        dead: false,
        breath,
        breath_max: 200,
        lava_time,
        lava_max,
        lava_wet,
        honey_wet: false,
        wet: false,
        top: [6010.0, 4500.0],
        gfx_off_y: 0.0,
        height: 42,
        buff_type,
        buff_time,
    }
}

/// `Main.DrawInterface_Resources_Buffs`'s flags: `buffNoTimeDisplay` (19, 27, 28, Main.cs 9220) as bit 2; no pets here.
fn buff_flags(t: i32) -> u8 {
    if matches!(t, 19 | 27 | 28) {
        4
    } else {
        0
    }
}

fn ui(flags: &dyn Fn(i32) -> u8) -> BarsUi<'_> {
    BarsUi {
        screen_width: 1152,
        screen_height: 864,
        screen_position: [5900.0, 4400.0],
        zoom: 1.0,
        ui_scale: 1.0,
        mouse_text_color: 230,
        cursor_scale: 0.98,
        mouse: [300, 200],
        player_inventory: false,
        ingame_options: false,
        in_fancy_ui: false,
        capture_active: false,
        in_game_ui_visible: false,
        using_gamepad: false,
        ignore_mouse_interface: false,
        mouse_left: false,
        mouse_left_release: false,
        mouse_right: false,
        mouse_right_release: false,
        expert_mode: false,
        vampire_seed: false,
        buff_flags: flags,
    }
}

const LABELS: BarLabels = BarLabels { life: "Life:", mana: "Mana", days: "d", hours: "h", minutes: "m", seconds: "s" };

fn lines_of(b: &UiBatch, a: &Assets, label: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pending = Vec::new();
    draw_lines(b, a, label, &mut out, &mut pending);
    out
}

/// The vanilla section: its lines (the header and draws); an empty file is a section vanilla did not draw.
fn check(got_all: &[String], expected: &str, what: &str) {
    // The UI record keeps one line per text call (`X`); the glyph lines (`G`) of the port's text are compared by the text_draw test.
    let got: Vec<String> = got_all.iter().filter(|l| !l.starts_with("G ")).cloned().collect();
    let got = &got[..];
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

fn run_state(state: &str, set: ResourceSet, vanilla_bars: &str, vanilla_breath: &str, vanilla_buffs: &str, a: &Assets, fonts: &TextFonts) {
    let flags = buff_flags;
    let u = ui(&flags);
    let p = player(state);
    let matrix = Some(Affine2::scale(1.0));
    // the layer's batch (Linear): the set's draw
    let mut bars = UiBatch::new();
    bars.begin(Blend::Alpha, SpriteSampler::Linear, matrix).unwrap();
    resource_set_draw(&mut bars, a, fonts, set, &p, &u, &LABELS).unwrap();
    bars.end().unwrap();
    check(&lines_of(&bars, a, "DrawInterface_25_ResourceBars"), vanilla_bars, &format!("{state} bars"));
    // breath (Point, the UI matrix)
    let mut breath = UiBatch::new();
    breath.begin(Blend::Alpha, SpriteSampler::Point, matrix).unwrap();
    breath_bubbles(&mut breath, a, &p, &u).unwrap();
    breath.end().unwrap();
    check(&lines_of(&breath, a, "DrawInterface_Resources_Breath"), vanilla_breath, &format!("{state} breath"));
    // buffs (Point): alpha is the client's, zero on the first frame
    let mut alpha = [0.0f32; 44];
    let mut bb = UiBatch::new();
    bb.begin(Blend::Alpha, SpriteSampler::Point, matrix).unwrap();
    let no_handler = |_: i32| None;
    buffs(&mut bb, a, fonts, &p, &u, &mut alpha, &no_handler, &LABELS).unwrap();
    bb.end().unwrap();
    check(&lines_of(&bb, a, "DrawInterface_Resources_Buffs"), vanilla_buffs, &format!("{state} buffs"));
}

#[test]
fn resource_bars_real_sizes() {
    let Some(mut a) = assets() else {
        eprintln!("resource_bars_real_sizes: no content folder, skipped");
        return;
    };
    let Some(fonts) = load_text_fonts(&mut a, "resource_bars_real_sizes") else {
        return;
    };
    let d = |s: &str| std::fs::read_to_string(format!("{}/tests/data/bars_{s}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let fancy = ResourceSet::FancyClassic { with_text: false };
    let cases: [(&str, ResourceSet); 9] = [
        ("barsclassic", ResourceSet::Classic),
        ("barsfancy", fancy),
        ("barsfancytext", ResourceSet::FancyClassic { with_text: true }),
        ("barshorizontal", ResourceSet::HorizontalBars { text_style: 0 }),
        ("barshorizontaltext", ResourceSet::HorizontalBars { text_style: 1 }),
        ("barshorizontalfull", ResourceSet::HorizontalBars { text_style: 2 }),
        ("breath", fancy),
        ("lava", fancy),
        ("buffs", fancy),
    ];
    for (state, set) in cases {
        let bars = d(&format!("{state}_25_ResourceBars.txt"));
        let breath = d(&format!("{state}_Resources_Breath.txt"));
        let buffs_txt = d(&format!("{state}_Resources_Buffs.txt"));
        run_state(state, set, &bars, &breath, &buffs_txt, &a, &fonts);
    }
}
