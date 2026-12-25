//! The in-world layers check (plan 70, 8c1 slices 1 and 2): the layers `ruler` (4), `laser_ruler` (3), `tile_grid` (6) and
//! `sign_bubble` (19) drawn with the port's `trs_ui::inworld` functions on the fixture of the vanilla probe
//! (`UI_RECORD=1 UI_STATE=inworld`, `csharp/spike/headless/DrawRecordProbe.cs`), and each layer's draw lines compared with the
//! vanilla record (`tests/data/inworld_vanilla.txt`, made by `tools/ui-inworld-check.py` from the run `reports/tmp-8/ui-inworld-g`,
//! equal to run `h`). The fixture values here are the probe's: screen 1152 x 864, screen position (5900, 4400), mouse (300, 200)
//! after the zoom setter, the player at (6000, 4500) with the 20 x 42 hitbox of `Player()`, velocity (3, 0), a sign at (6100, 4500).
//! The alpha of the tile grid starts at 0 (`MouseBuildingGridAlpha`). No game install is needed.

mod common;

use trs_render::ui::{Affine2, UiBatch};
use trs_render::{Blend, SpriteSampler};

use common::draw_lines;
use trs_ui::draw::Assets;
use trs_render::ui::UiError;
use trs_ui::draw::DrawInput;
use trs_ui::inworld::{
    entity_markers, fancy_ui_layer, laser_ruler, ruler, sign_bubble, smart_cursor_targets, tile_grid, wire_selection, FancyUiHost, NpcMark,
    PlayerView, Screen, SmartCursorInput, WiresInput, WiresRadial, WiresSettings,
};
use trs_ui::tree::ElementTree;
use trs_ui::user_interface::{FrameInput, UserInterface};
use trs_ui::widgets::new_panel;
use trs_ui::StyleDimension;

fn assets() -> Assets {
    let mut a = Assets::new();
    a.add("Images/Extra_2", 16, 80);
    a.add("Images/Extra_68", 18, 36);
    a.add("Images/UI/Radial", 112, 112);
    a.add("Images/Chat2", 32, 28);
    a.add("Images/Extra_199", 16, 72);
    a.add("Images/MagicPixel", 1, 1000); // the vanilla record gives the texture as 1 x 1000 (the source rectangle is 1 x 1)
    a.add("Images/UI/SmartCursorArrow", 144, 18);
    a
}

fn screen() -> Screen {
    Screen { width: 1152, height: 864, position: [5900.0, 4400.0], mouse: [300, 200], grav_dir: 1.0 }
}

fn player() -> PlayerView {
    PlayerView {
        position: [6000.0, 4500.0],
        width: 20,
        height: 42,
        velocity: [3.0, 0.0],
        shadow_pos2: [5998.0, 4500.0],
        ruler_line: true,
        ruler_grid: true,
        builder_ruler: 0,
        builder_grid: 0,
        spectating: -1,
        dead: false,
    }
}

/// A layer's batch: one `Begin` (alpha, the sampler of the record, the identity matrix of the probe's zoom), the layer's draws, `End`.
fn layer_batch(sampler: SpriteSampler, f: impl FnOnce(&mut UiBatch)) -> UiBatch {
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, sampler, Some(Affine2::scale(1.0))).unwrap();
    f(&mut b);
    b.end().unwrap();
    b
}

#[test]
fn in_world_layers_equal_vanilla_per_call() {
    let a = assets();
    let (s, p) = (screen(), player());
    let mut lines: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();

    let b = layer_batch(SpriteSampler::Point, |b| {
        laser_ruler(b, &a, &s, &p).unwrap();
    });
    draw_lines(&b, &a, "DrawInterface_3_LaserRuler", &mut lines, &mut pending);

    let mut shown = None;
    let b = layer_batch(SpriteSampler::Point, |b| {
        shown = ruler(b, &a, &s, &p).unwrap();
    });
    assert_eq!(shown, Some([11, 4]), "rulerLineDisplayValues: 11 tiles right, 4 down (1 + 11 + 4 = the 16 vanilla ruler draws)");
    draw_lines(&b, &a, "DrawInterface_4_Ruler", &mut lines, &mut pending);

    let mut alpha = 0.0f32;
    let b = layer_batch(SpriteSampler::Point, |b| {
        alpha = tile_grid(b, &a, &s, &p, true, false, alpha).unwrap();
    });
    draw_lines(&b, &a, "DrawInterface_6_TileGridOption", &mut lines, &mut pending);

    let b = layer_batch(SpriteSampler::Linear, |b| {
        sign_bubble(b, &a, &s, &p, Some([6100, 4500]), 0).unwrap();
    });
    draw_lines(&b, &a, "DrawInterface_19_SignTileBubble", &mut lines, &mut pending);

    let expected: Vec<&str> = include_str!("data/inworld_vanilla.txt").lines().collect();
    let got: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
    assert_eq!(got.len(), expected.len(), "line count");
    for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
        assert_eq!(g, e, "line {}", i + 1);
    }
}

#[test]
fn ruler_is_off_when_spectating_or_toggled_off() {
    let a = assets();
    let s = screen();
    let mut p = player();
    p.spectating = 2;
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    assert_eq!(ruler(&mut b, &a, &s, &p).unwrap(), None);
    p = player();
    p.builder_ruler = 1;
    assert_eq!(ruler(&mut b, &a, &s, &p).unwrap(), None);
    b.end().unwrap();
    assert!(b.calls().is_empty(), "no ruler draw when off");
}

#[test]
fn tile_grid_fades_out_when_off() {
    let a = assets();
    let s = screen();
    let p = player();
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    let alpha = tile_grid(&mut b, &a, &s, &p, false, false, 0.5).unwrap();
    assert!((alpha - 0.45).abs() < 1e-6, "clamp(alpha - 0.05)");
    b.end().unwrap();
    assert!(b.calls().is_empty());
}

#[test]
fn sign_bubble_is_off_without_a_sign() {
    let a = assets();
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
    sign_bubble(&mut b, &a, &screen(), &player(), None, 0).unwrap();
    b.end().unwrap();
    assert!(b.calls().is_empty());
}

// ---- layer 9, Wire Selection (8c1 part 2): six vanilla runs (`ui-wires-{a,c,e,g,i,k}`, each equal to its pair `{b,d,f,h,j,l}`) ----

fn wire_assets() -> Assets {
    let mut a = Assets::new();
    for (n, w) in [(0, 40), (1, 40), (2, 32), (3, 32), (4, 32), (5, 32), (6, 32), (7, 32), (8, 40), (9, 40), (10, 32)] {
        a.add(&format!("Images/UI/Wires_{n}"), w, w);
    }
    a.add("Images/UI/BuilderIcons", 160, 32);
    a
}

/// The probe's fixture of `UI_STATE=wires`: the mouse at (300, 200) on a 1152 x 864 screen, no chat, no gamepad, nothing carried.
fn wire_input(item: i32) -> WiresInput {
    WiresInput {
        held_type: item,
        held_is_air: false,
        talk_npc: -1,
        screen: [1152, 864],
        mouse_screen: [300.0, 200.0],
        ..Default::default()
    }
}

#[test]
fn wire_selection_equals_vanilla_per_call() {
    let a = wire_assets();
    // (label, held item, ToolMode, the flower's position when open, the cursor area's fade when preset)
    let runs: [(&str, i32, u32, Option<[f32; 2]>, f32); 6] = [
        ("a", 3611, 1, Some([300.0, 200.0]), 0.0),
        ("c", 3611, 50, Some([255.0, 200.0]), 0.0),
        ("e", 3625, 12, Some([330.0, 170.0]), 0.0),
        ("g", 3611, 63, None, 0.0),
        ("i", 3611, 17, None, 0.0),
        ("k", 3611, 17, None, 0.8),
    ];
    let mut lines: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    for (label, item, mode, open, opacity) in runs {
        let mut radial = WiresRadial { line_opacity: opacity, ..Default::default() };
        if let Some(p) = open {
            radial.active = true;
            radial.position = p;
        }
        let mut settings = WiresSettings::new(mode);
        let mut input = wire_input(item);
        let b = layer_batch(SpriteSampler::Point, |b| {
            wire_selection(b, &a, &mut radial, &mut settings, &mut input, false, |_| Ok(())).unwrap();
        });
        draw_lines(&b, &a, &format!("wires-{label}"), &mut lines, &mut pending);
        if open == Some([300.0, 200.0]) {
            assert!(input.mouse_interface, "the hovered centre icon sets mouseInterface");
            assert!(radial.on_wires_menu);
        }
    }
    let expected: Vec<&str> = include_str!("data/inworld_wires_vanilla.txt").lines().collect();
    let got: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
    assert_eq!(got.len(), expected.len(), "line count");
    for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
        assert_eq!(g, e, "line {}", i + 1);
    }
}

#[test]
fn wire_radial_opens_on_right_click_and_closes_on_the_second() {
    let a = wire_assets();
    let mut radial = WiresRadial::default();
    let mut settings = WiresSettings::default();
    let mut input = wire_input(3611);
    input.mouse_right = true;
    input.mouse_right_release = true;
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    radial.update(&mut settings, &input);
    assert!(radial.active, "a right click with the wrench opens the flower at the mouse");
    assert_eq!(radial.position, [300.0, 200.0]);
    radial.update(&mut settings, &input);
    assert!(!radial.active, "the second click closes it");
    // not with another item, with a hovered NPC, or with an item on the mouse
    for tweak in 0..3 {
        let mut i2 = input;
        match tweak {
            0 => i2.held_type = 3,
            1 => i2.hovering_over_npc = true,
            _ => i2.mouse_item_type = 1,
        }
        let mut r2 = WiresRadial::default();
        r2.update(&mut settings, &i2);
        assert!(!r2.active, "tweak {tweak}");
    }
    let _ = (&a, &mut b);
}

#[test]
fn wire_cursor_area_fades_in_by_a_twentieth_and_is_off_without_the_wrench() {
    let mut settings = WiresSettings::default();
    let mut radial = WiresRadial::default();
    let input = wire_input(3611);
    radial.update(&mut settings, &input);
    assert!((radial.line_opacity - 0.05).abs() < 1e-6, "one frame: 0.05");
    let mut other = wire_input(3);
    // with the last wrench held being the actuator one (`_lastActuatorEnabled` 2), another item fades the cursor area out by 0.05
    let mut r2 = WiresRadial { line_opacity: 0.5, ..Default::default() };
    r2.update(&mut settings, &other);
    assert!((r2.line_opacity - 0.45).abs() < 1e-6, "no wrench: min 0, the fade steps down");
    let mut fresh = WiresSettings::default();
    let mut r2 = WiresRadial { line_opacity: 0.5, ..Default::default() };
    r2.update(&mut fresh, &other);
    assert_eq!(r2.line_opacity, 0.0, "no wrench ever held: not the actuator wrench, no gamepad: the fade is cut to 0");
    other.held_type = 3625; // no actuators on this wrench: the cursor area stays hidden (not on a gamepad)
    let mut r3 = WiresRadial::default();
    r3.update(&mut WiresSettings::default(), &other);
    assert_eq!(r3.line_opacity, 0.0);
}

#[test]
fn wire_toggle_by_click_on_the_hovered_icon() {
    let a = wire_assets();
    let mut radial = WiresRadial { active: true, position: [300.0, 200.0], ..Default::default() };
    let mut settings = WiresSettings::new(1);
    let mut input = wire_input(3611);
    input.mouse_left = true;
    input.mouse_left_release = true;
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
    radial.update(&mut settings, &input);
    radial.draw(&mut b, &a, &mut settings, &mut input).unwrap();
    // the mouse is on the centre icon (item 4): it toggles the cutter
    assert_eq!(settings.tool_mode, 1 | 0x20);
    assert!(radial.active, "a click on an icon keeps the flower open");
}

// ---- layer 12, Fancy UI (8c1 part 2): one window ----

/// A host with the fancy UI open and nothing drawn by the other steps' parts: the bars (8c2), the mouse over and the cursor (8e1).
struct Host {
    calls: Vec<&'static str>,
}

impl FancyUiHost for Host {
    fn in_fancy_ui(&self) -> bool {
        true
    }
    fn game_menu(&self) -> bool {
        false
    }
    fn virtual_keyboard_context(&self) -> Option<i32> {
        None
    }
    fn screen_width(&self) -> i32 {
        1152
    }
    fn using_gamepad(&self) -> bool {
        false
    }
    fn clear_mouse_text(&mut self) {
        self.calls.push("mouse_text=false");
    }
    fn set_mouse_interface(&mut self) {
        self.calls.push("mouse_interface");
    }
    fn gui_bars_draw(&mut self, _: &mut UiBatch) -> Result<(), UiError> {
        self.calls.push("bars");
        Ok(())
    }
    fn gui_chat_draw(&mut self, _: &mut UiBatch) -> Result<(), UiError> {
        self.calls.push("chat");
        Ok(())
    }
    fn draw_mouse_over(&mut self, _: &mut UiBatch) -> Result<(), UiError> {
        self.calls.push("mouse_over");
        Ok(())
    }
    fn draw_cursor(&mut self, _: &mut UiBatch) -> Result<(), UiError> {
        self.calls.push("cursor");
        Ok(())
    }
    fn clear_ingame_ui_state(&mut self) {
        self.calls.push("clear_state");
    }
}

fn fancy_ui() -> UserInterface {
    let mut a = Assets::new();
    a.add("Images/UI/PanelBackground", 28, 28);
    a.add("Images/UI/PanelBorder", 28, 28);
    let mut tree = ElementTree::new([1152.0, 864.0], 1.0);
    let state = tree.new_state("UIState");
    let panel = new_panel(&mut tree, &a, None);
    {
        let e = tree.get_mut(panel);
        e.left = StyleDimension::new(100.0, 0.0);
        e.top = StyleDimension::new(80.0, 0.0);
        e.width = StyleDimension::new(300.0, 0.0);
        e.height = StyleDimension::new(200.0, 0.0);
    }
    tree.append(state, panel);
    let mut ui = UserInterface::new(tree);
    let quiet = FrameInput { mouse: [300.0, 200.0], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: false, ignore_mouse_interface: false };
    ui.set_state(Some(state), &quiet);
    ui
}

#[test]
fn fancy_ui_layer_draws_the_window_first_as_vanilla_and_returns_false() {
    let mut a = Assets::new();
    a.add("Images/UI/PanelBackground", 28, 28);
    a.add("Images/UI/PanelBorder", 28, 28);
    let mut ui = fancy_ui();
    let mut host = Host { calls: Vec::new() };
    let begin = |b: &mut UiBatch| b.begin(Blend::Alpha, SpriteSampler::Linear, Some(Affine2::scale(1.0)));
    let mut b = UiBatch::new();
    // the probe's own Begin of the layer (the layer's first act is `spriteBatch.End()`)
    b.begin(Blend::Alpha, SpriteSampler::Linear, Some(Affine2::scale(1.0))).unwrap();
    let input = DrawInput { mouse: [300.0, 200.0], ..Default::default() };
    let result = fancy_ui_layer(&mut b, &mut ui, input, &mut host, begin).unwrap();
    b.end().unwrap();
    assert!(!result, "an open fancy UI that is not the virtual keyboard stops the layers after it");
    assert_eq!(host.calls, vec!["mouse_text=false", "bars", "mouse_over", "cursor"], "IngameFancyUI.Draw's order (no element is under the mouse)");
    let mut lines = Vec::new();
    let mut pending = Vec::new();
    draw_lines(&b, &a, "DrawInterface_12_IngameFancyUI", &mut lines, &mut pending);
    // the probe's record skips a batch without a call; the port's batch keeps the layer's first (empty) Begin as a pending line
    let first_b = lines.iter().position(|l| l.starts_with("B ")).unwrap();
    assert!(lines[first_b + 1].starts_with("B "), "the empty first batch is the probe's own Begin");
    lines.remove(first_b);
    let expected: Vec<&str> = include_str!("data/inworld_fancy_vanilla.txt").lines().collect();
    assert!(expected.len() > lines.len(), "vanilla's layer also draws the bars (8c2), which the host part does here");
    for (i, (g, e)) in lines.iter().zip(expected.iter()).enumerate() {
        assert_eq!(g, e, "line {}", i + 1);
    }
    assert!(
        expected[lines.len()].starts_with("T Images/UI/PlayerResourceSets/"),
        "the lines after the window are GUIBarsDraw's (the hearts): {}",
        expected[lines.len()]
    );
}

#[test]
fn fancy_ui_layer_is_off_without_the_fancy_ui() {
    struct Closed(Host);
    impl FancyUiHost for Closed {
        fn in_fancy_ui(&self) -> bool {
            false
        }
        fn game_menu(&self) -> bool {
            self.0.game_menu()
        }
        fn virtual_keyboard_context(&self) -> Option<i32> {
            None
        }
        fn screen_width(&self) -> i32 {
            1152
        }
        fn using_gamepad(&self) -> bool {
            false
        }
        fn clear_mouse_text(&mut self) {}
        fn set_mouse_interface(&mut self) {}
        fn gui_bars_draw(&mut self, _: &mut UiBatch) -> Result<(), UiError> {
            panic!("not drawn")
        }
        fn gui_chat_draw(&mut self, _: &mut UiBatch) -> Result<(), UiError> {
            Ok(())
        }
        fn draw_mouse_over(&mut self, _: &mut UiBatch) -> Result<(), UiError> {
            Ok(())
        }
        fn draw_cursor(&mut self, _: &mut UiBatch) -> Result<(), UiError> {
            Ok(())
        }
        fn clear_ingame_ui_state(&mut self) {}
    }
    let mut ui = fancy_ui();
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
    let begin = |b: &mut UiBatch| b.begin(Blend::Alpha, SpriteSampler::Linear, Some(Affine2::scale(1.0)));
    let r = fancy_ui_layer(&mut b, &mut ui, DrawInput::default(), &mut Closed(Host { calls: vec![] }), begin).unwrap();
    b.end().unwrap();
    assert!(r, "not in the fancy UI: the layers go on (the state is still drawn, as vanilla does)");
}

/// Layers 1_2 (Entity Markers) and 2 (Smart Cursor Targets) on the fixture of `UI_STATE=smartcursor` (run `reports/tmp-8/ui-smartcursor-e`,
/// equal to `-f`): a Blue Slime (NPC 7) at (6060, 4480) is the minion target, a summon is held, the smart cursor is on tile
/// (376, 281) with the locked direction (0, -1); the lighting is the no-lights stub's black (0, 0, 0, 255) and the tile above is air.
#[test]
fn smart_cursor_and_entity_markers_equal_vanilla_per_call() {
    let a = assets();
    let (s, p) = (screen(), player());
    let mut lines: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();

    let mut npcs = vec![NpcMark { active: false, position: [0.0, 0.0], width: 0, height: 0 }; 8];
    npcs[7] = NpcMark { active: true, position: [6060.0, 4480.0], width: 24, height: 18 };
    let b = layer_batch(SpriteSampler::Point, |b| {
        entity_markers(b, &a, &s, &p, true, &npcs, 7, 0.0).unwrap();
    });
    draw_lines(&b, &a, "DrawInterface_1_2_DrawEntityMarkersInWorld", &mut lines, &mut pending);

    let sc = SmartCursorInput {
        showing: true,
        x: 376,
        y: 281,
        locked: Some([0, -1]),
        lighting: [0, 0, 0, 255],
        locked_tile_active: false,
        locked_tile_replaceable: false,
    };
    let b = layer_batch(SpriteSampler::Point, |b| {
        smart_cursor_targets(b, &a, &s, &p, &sc, 0.0).unwrap();
    });
    draw_lines(&b, &a, "DrawInterface_2_SmartCursorTargets", &mut lines, &mut pending);

    let expected: Vec<&str> = include_str!("data/inworld_smartcursor_vanilla.txt").lines().collect();
    let got: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
    assert_eq!(got.len(), expected.len(), "line count");
    for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
        assert_eq!(g, e, "line {}", i + 1);
    }
}

#[test]
fn smart_cursor_and_markers_draw_nothing_when_hidden_dead_or_not_summoning() {
    let a = assets();
    let (s, mut p) = (screen(), player());
    let npcs = vec![NpcMark { active: true, position: [6060.0, 4480.0], width: 24, height: 18 }; 8];
    let sc = SmartCursorInput { showing: true, x: 376, y: 281, locked: Some([0, -1]), lighting: [0, 0, 0, 255], locked_tile_active: false, locked_tile_replaceable: false };
    let mut b = UiBatch::new();
    b.begin(Blend::Alpha, SpriteSampler::Point, Some(Affine2::scale(1.0))).unwrap();
    smart_cursor_targets(&mut b, &a, &s, &p, &SmartCursorInput { showing: false, ..sc }, 0.0).unwrap();
    assert!(b.calls().is_empty(), "the cursor is hidden");
    entity_markers(&mut b, &a, &s, &p, false, &npcs, 7, 0.0).unwrap();
    assert!(b.calls().is_empty(), "no summon held");
    p.dead = true;
    smart_cursor_targets(&mut b, &a, &s, &p, &sc, 0.0).unwrap();
    entity_markers(&mut b, &a, &s, &p, true, &npcs, 7, 0.0).unwrap();
    assert!(b.calls().is_empty(), "dead: nothing");
    p.dead = false;
    // A blocked target (active, not replaceable) gets no arrow: only the 8 squares are drawn.
    smart_cursor_targets(&mut b, &a, &s, &p, &SmartCursorInput { locked_tile_active: true, ..sc }, 0.0).unwrap();
    assert_eq!(b.calls().len(), 8, "squares only");
}

// Layer 14, Entity Health Bars (plan 70, 8c1 part 4). The fixture is the `healthbars` state of `DrawRecordProbe.cs` (run letters
// f/g for settings 1 and h/i for settings 2, each pair cmp equal). The NPC values are the probe's prints; the reads are the
// probe's: Lighting.Brightness 0 (the no-lights stub), Lighting.GetColor black, Collision.CanHit true. The worm mark splits the
// vanilla section, so the expected files hold the layer as one section.
use trs_ui::inworld::{entity_health_bars, BarWorld, HealthBarReads, NpcBar};

fn health_bar_assets() -> Assets {
    let mut a = Assets::new();
    a.add("Images/HealthBar1", 36, 12);
    a.add("Images/HealthBar2", 36, 12);
    a.add("Images/UI/UI_quickicon1", 6, 16);
    a
}

struct FixtureReads;

impl HealthBarReads for FixtureReads {
    fn brightness(&self, _x: i32, _y: i32) -> f32 {
        0.0
    }
    fn lighting(&self, _tile: [i32; 2]) -> [u8; 4] {
        [0, 0, 0, 255]
    }
    fn can_hit(&self, _a: [f32; 2], _b: [f32; 2]) -> bool {
        true
    }
}

fn health_bar_npcs() -> Vec<NpcBar> {
    let base = NpcBar {
        active: false,
        type_: 0,
        life: 0,
        life_max: 0,
        position: [0.0, 0.0],
        width: 0,
        height: 0,
        gfx_off_y: 0.0,
        ai0: 0.0,
        scale: 1.0,
        show_life: true,
        name_over: 0.0,
        net_offset: [0.0, 0.0],
        real_life: -1,
        shimmer_transparency: 0.0,
        homeless: false,
        show_indicator: false,
        town_npc: false,
        town_slime: false,
    };
    let mk = |t: i32, life: i32, max: i32, pos: [f32; 2], w: i32, h: i32, scale: f32| NpcBar {
        active: true,
        type_: t,
        life,
        life_max: max,
        position: pos,
        width: w,
        height: h,
        scale,
        ..base.clone()
    };
    let mut v = vec![base.clone(); 12];
    v[3] = NpcBar { net_offset: [2.0, -3.0], ..mk(1, 12, 25, [6340.0, 4560.0], 24, 18, 1.0) };
    v[4] = NpcBar { name_over: 0.5, ..mk(4, 933, 2800, [6480.0, 4420.0], 100, 110, 1.0) };
    v[5] = NpcBar { shimmer_transparency: 0.5, ..mk(1, 5, 25, [6420.0, 4600.0], 24, 18, 1.0) };
    v[6] = mk(134, 40000, 80000, [6600.0, 4500.0], 47, 47, 1.25);
    v[7] = NpcBar { real_life: 6, ..mk(135, 79999, 80000, [6640.0, 4500.0], 47, 47, 1.25) };
    v[8] = NpcBar { real_life: 6, ..mk(136, 79999, 80000, [6680.0, 4500.0], 47, 47, 1.25) };
    v[9] = mk(7, 50, 100, [6300.0, 4480.0], 22, 22, 1.0);
    v[10] = mk(9, 99, 100, [6320.0, 4520.0], 22, 22, 1.0);
    v[11] = NpcBar { homeless: true, town_npc: true, ..mk(22, 249, 250, [6040.0, 4470.0], 18, 40, 1.0) };
    v
}

#[test]
fn entity_health_bars_equal_vanilla_per_call() {
    let cases = [
        (1, include_str!("data/inworld_healthbars_s1_vanilla.txt")),
        (2, include_str!("data/inworld_healthbars_s2_vanilla.txt")),
    ];
    for (settings, expected_text) in cases {
        let a = health_bar_assets();
        let (s, p) = (screen(), player());
        let mut npcs = health_bar_npcs();
        let world = BarWorld { settings, expert_mode: false, time_hourly: 0.0 };
        let mut destroyer = [0.0f32, 0.0];
        let b = layer_batch(SpriteSampler::Linear, |b| {
            destroyer = entity_health_bars(b, &a, &s, &p, &mut npcs, &FixtureReads, world, [0.0, 0.0]).unwrap();
        });
        // The Destroyer's nearest segment (the head, slot 6) sets destroyerHB to its position: the layer's arithmetic.
        assert_eq!(destroyer, [6600.0, 4500.0], "destroyerHB at settings {settings}");
        // The netOffset add is taken back after each NPC: the positions are the probe's again.
        assert_eq!(npcs[3].position, [6340.0, 4560.0]);
        let mut lines: Vec<String> = Vec::new();
        let mut pending: Vec<String> = Vec::new();
        draw_lines(&b, &a, "DrawInterface_14_EntityHealthBars", &mut lines, &mut pending);
        let expected: Vec<&str> = expected_text.lines().collect();
        let got: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
        assert_eq!(got.len(), expected.len(), "line count at settings {settings}");
        for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
            assert_eq!(g, e, "settings {settings} line {}", i + 1);
        }
    }
}

#[test]
fn entity_health_bars_draw_nothing_when_off() {
    let a = health_bar_assets();
    let (s, p) = (screen(), player());
    let mut npcs = health_bar_npcs();
    let world = BarWorld { settings: 0, expert_mode: false, time_hourly: 0.0 };
    let b = layer_batch(SpriteSampler::Linear, |b| {
        entity_health_bars(b, &a, &s, &p, &mut npcs, &FixtureReads, world, [1.0, 2.0]).unwrap();
    });
    assert!(b.calls().iter().all(|c| !matches!(c, trs_render::ui::UiCall::Texture { .. })), "no texture draws with HealthBarDrawSettings 0");
}

// Layer 20, MP player names (plan 70, 8c1 part 4). The fixture is the `mpnames` state of `DrawRecordProbe.cs` with
// UI_MP_NETMODE=1 (run letters j and k, cmp equal): the local player (slot 0, team 1, not active in the probe), Anna (team 1,
// off screen), Ben (team 1, on screen) and Cy (team 2, not drawn). netMode is 1 only while the overlay draws (the probe wraps
// it). The vanilla record has no glyph lines, and it writes the null sampler (XNA's LinearClamp default): the expected file
// holds Linear/Clamp in its place.
use trs_ui::inworld::{mp_player_names, MpPlayer, NamesWorld};
use trs_ui::textdraw::TextInput;

fn mp_players() -> Vec<MpPlayer> {
    let mk = |team: i32, name: &str, pos: [f32; 2]| MpPlayer {
        active: true,
        dead: false,
        ghost: false,
        spectating: -1,
        team,
        name: name.encode_utf16().collect(),
        position: pos,
        width: 20,
        height: 42,
        gfx_off_y: 0.0,
        net_offset: [0.0, 0.0],
        chat_time_left: 0,
        emote_time: 0,
        stat_life: 0,
        stat_life_max2: 0,
    };
    vec![
        MpPlayer { active: false, ..mk(1, "probe", [6000.0, 4500.0]) },
        mk(1, "Anna", [6200.0, 4500.0]),
        mk(1, "Ben", [6400.0, 4480.0]),
        mk(2, "Cy", [6300.0, 4520.0]),
    ]
}

fn mp_world(net_mode: i32) -> NamesWorld {
    NamesWorld {
        net_mode,
        zoom: 1.0,
        plate_distance: 2000,
        mouse_text_color: 0,
        team_colors: [[255, 255, 255], [218, 59, 59], [59, 218, 85], [59, 149, 218], [242, 221, 100], [224, 100, 242]],
        my: 0,
        ui_scale: 1.0,
        screen_size: [1152.0, 864.0],
    }
}

#[test]
fn mp_player_names_equal_vanilla_per_call() {
    let mut a = assets();
    a.add("Images/UI/Glyphs_0", 700, 84);
    let Some(fonts) = common::load_text_fonts(&mut a, "inworld_names") else { return };
    let (s, players) = (screen(), mp_players());
    let input = TextInput { pulse: 0, mouse: [300.0, 200.0], glyph_time: 0.0 };
    let mut batch = UiBatch::new();
    mp_player_names(&mut batch, &a, &fonts, &input, &s, &players, &mp_world(1), &|n| format!("({} ft)", n)).unwrap();
    batch.end().unwrap();
    let mut lines: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    draw_lines(&batch, &a, "DrawInterface_20_MultiplayerPlayerNames", &mut lines, &mut pending);
    lines.retain(|l| !l.starts_with("G "));
    let expected: Vec<&str> = include_str!("data/inworld_names_vanilla.txt").lines().collect();
    let got: Vec<&str> = lines.iter().map(|s| s.as_str()).collect();
    assert_eq!(got.len(), expected.len(), "line count");
    for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
        assert_eq!(g, e, "line {}", i + 1);
    }
}

#[test]
fn mp_player_names_draw_nothing_in_single_player() {
    let mut a = assets();
    a.add("Images/UI/Glyphs_0", 700, 84);
    let Some(fonts) = common::load_text_fonts(&mut a, "inworld_names_sp") else { return };
    let (s, players) = (screen(), mp_players());
    let input = TextInput { pulse: 0, mouse: [300.0, 200.0], glyph_time: 0.0 };
    let mut batch = UiBatch::new();
    mp_player_names(&mut batch, &a, &fonts, &input, &s, &players, &mp_world(0), &|n| format!("({} ft)", n)).unwrap();
    assert!(batch.calls().is_empty() && batch.begins().is_empty(), "netMode 0 draws nothing (vanilla returns at once)");
}
