//! `IngameOptions` helpers and the dispatcher (plan 70, 8g4a5; `IngameOptions.cs` 1468-1607): `MouseOver` (1468), 
//! `GetExpectedRectangleForNotification` (1532), `DrawValue` (1537). `DrawLeftSide`, `DrawRightSide` and `DrawValueBar` are in
//! `ingame_options.rs` (built with cuts 1 and 2). [`draw`] runs the four cuts of `Draw` in order; [`layer`] is
//! `Main.DrawInterface_11_IngameOptionsMenu` (Main.cs 47162), the single entry point of the layer `Vanilla: Ingame Options`
//! (the 14th layer of the plan's numbering, index 11 of `SetupDrawInterfaceLayers`).
//!
//! Layer wiring (the `chat_layer.rs` pattern): `layers::LayerTable::vanilla` already names the layer and its scale; this module
//! carries [`LAYER_NAME`] and [`LAYER_SCALE`] and draws into the open batch (the caller's layer runner owns `Begin`/`End`).
//! The layer returns false while the window is open (it stops the layers after it), true otherwise.

use crate::ingame_options::{Ctx, IngameOptionsEvent as E, OptionsDraw, OptionsHook, Pass, GRAY, WHITE};
use crate::ingame_options_a::draw_a1;
use crate::link_points::{LinkPointOut, ShortcutsOut};
use crate::ingame_options_b::draw_a2;
use crate::ingame_options_c::draw_a3;
use crate::ingame_options_d::draw_a4;
use crate::layers::ScaleType;
use crate::map_overlay::cs_int;
use crate::menu::Rgba;

pub const LAYER_NAME: &str = "Vanilla: Ingame Options";
pub const LAYER_SCALE: ScaleType = ScaleType::Ui;

/// `IngameOptions.Draw` (113-1467): the four cuts in order. Returns the final pass.
pub fn draw(c: &mut Ctx) -> Pass {
    let mut pass = draw_a1(c);
    draw_a2(c, &mut pass);
    draw_a3(c, &mut pass);
    draw_a4(c, &mut pass);
    link_points_right(c, &pass);
    pass
}

/// The right column's link points (IngameOptions.cs 1446-1457): `zero` is (-40, 0) when `flag` (wide text), and each
/// row that is not skipped (`skipRightSlot`) records `SetPosition(2930 + num12, vector6 + zero + vector7 * (num25 + 1))`,
/// then `Shortcuts.INGAMEOPTIONS_BUTTONS_RIGHT = num12`. `vector6` and `vector7` are the pass's final `anchor_r` and `off_r`.
pub fn link_points_right(c: &mut Ctx, pass: &Pass) {
    let f = &pass.f;
    let zero = if f.wide { [-40.0f32, 0.0] } else { [0.0f32, 0.0] };
    let mut num12 = 0;
    for num25 in 0..pass.right_count {
        if !c.st.skip_right_slot[num25 as usize] {
            let k = (num25 + 1) as f32;
            let position = [f.anchor_r[0] + zero[0] + f.off_r[0] * k, f.anchor_r[1] + zero[1] + f.off_r[1] * k];
            c.out.link_points.push(LinkPointOut { id: 2930 + num12, position });
            num12 += 1;
        }
    }
    c.out.shortcuts.push(ShortcutsOut::IngameOptionsButtonsRight(num12));
}

/// `DrawInterface_11_IngameOptionsMenu`: with the window closed it draws nothing and returns true; open, it runs the map hook,
/// `SetZoom_UI`, the batch restart, `Draw` and the interact icon hook and returns false.
pub fn layer(c: &mut Ctx, window_open: bool) -> bool {
    if !window_open {
        return true;
    }
    for h in [OptionsHook::MapOrMinimap, OptionsHook::SetZoomUi, OptionsHook::RestartBatchUiMatrix] {
        c.out.draws.push(OptionsDraw::Hook(h));
    }
    draw(c);
    c.out.draws.push(OptionsDraw::Hook(OptionsHook::InteractItemIcon));
    false
}

/// `IngameOptions.MouseOver` (1468-1482). `mouse_screen` is `Main.MouseScreen`; the events are `Main.mouseText = true` and
/// `MouseText(text, 0, 0)`; the text is consumed.
pub fn mouse_over(c: &mut Ctx, window_open: bool, mouse_screen: [f32; 2]) {
    if !window_open {
        return;
    }
    let r = c.st.gui_hover;
    if crate::ingame_options::rect_contains(r, [cs_int(mouse_screen[0]), cs_int(mouse_screen[1])]) {
        c.out.events.push(E::SetMouseTextFlag(true));
    }
    if let Some(t) = c.st.mouse_over_text.take() {
        c.out.events.push(E::MouseText(t));
    }
}

/// `GetExpectedRectangleForNotification` (1532): `Utils.CenteredRectangle(anchor + offset * (1 + i), (areaWidth, offset.Y - 4))`.
pub fn expected_rectangle_for_notification(item_index: i32, anchor: [f32; 2], offset: [f32; 2], area_width: i32) -> [i32; 4] {
    let k = (1 + item_index) as f32;
    let center = [anchor[0] + offset[0] * k, anchor[1] + offset[1] * k];
    let size = [area_width as f32, offset[1] - 4.0];
    [cs_int(center[0] - size[0] / 2.0), cs_int(center[1] - size[1] / 2.0), cs_int(size[0]), cs_int(size[1])]
}

/// `DrawValue` (1537-1562): a value text left-aligned at `valuePosition`, grey, white when hovered (`over` replaces it when it is
/// not `default(Color)`); advances `valuePosition.X`. True when it hovers and consumes the hover.
pub fn draw_value(c: &mut Ctx, txt: &str, scale: f32, over: Option<Rgba>) -> bool {
    let mut color = GRAY;
    let m = c.env.measure_mouse_text(txt);
    let v = [m[0] * scale, m[1] * scale];
    let vp = c.st.value_position;
    let rect = [cs_int(vp[0]), cs_int(vp[1]) - cs_int(v[1]) / 2, cs_int(v[0]), cs_int(v[1])];
    let hit = crate::ingame_options::rect_contains(rect, c.inp.mouse);
    if hit {
        color = WHITE;
    }
    if let Some(o) = over {
        color = o;
    }
    c.out.draws.push(OptionsDraw::BorderString { text: txt.to_string(), pos: vp, color, scale, anchor: [0.0, 0.5] });
    c.st.value_position[0] += v[0];
    if !c.st.can_consume_hover {
        return false;
    }
    if hit {
        c.st.can_consume_hover = false;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingame_options::tests::{input, TestEnv};
    use crate::ingame_options::{ColorSliders, IngameOptionsInput, IngameOptionsOut, IngameOptionsState};
    use crate::menu::MenuOption;

    fn run(st: &mut IngameOptionsState, inp: &IngameOptionsInput) -> IngameOptionsOut {
        let env = TestEnv;
        let mut out = IngameOptionsOut::default();
        let mut c = Ctx { st, inp, env: &env, out: &mut out };
        draw(&mut c);
        out
    }

    fn count(out: &IngameOptionsOut, f: impl Fn(&OptionsDraw) -> bool) -> usize {
        out.draws.iter().filter(|d| f(d)).count()
    }
    fn texts(out: &IngameOptionsOut) -> Vec<String> {
        out.draws
            .iter()
            .filter_map(|d| match d {
                OptionsDraw::BorderString { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }
    fn is_text(d: &OptionsDraw) -> bool {
        matches!(d, OptionsDraw::BorderString { .. })
    }
    fn is_sprite(d: &OptionsDraw) -> bool {
        matches!(d, OptionsDraw::Sprite(_))
    }
    fn is_hook(d: &OptionsDraw) -> bool {
        matches!(d, OptionsDraw::Hook(_))
    }

    fn cat_input(cat: i32) -> (IngameOptionsState, IngameOptionsInput) {
        let mut st = IngameOptionsState { category: cat, ..Default::default() };
        st.right_scale = [1.0; 20];
        let mut i = input();
        i.display_modes = vec![[1280, 720], [1920, 1080], [2560, 1440]];
        i.pending_resolution = [1920, 1080];
        i.bg_scroll = 50;
        i.mouse_color_slider = ColorSliders { hue: 0.5, saturation: 0.5, luminance: 0.5, alpha: 1.0 };
        i.mouse_border_color_slider = ColorSliders { hue: 0.25, saturation: 0.5, luminance: 0.5, alpha: 0.5 };
        (st, i)
    }

    /// A bar is 1 frame + 167 blips + 1 slider (the mouse is outside, so no highlight).
    const BAR: usize = 169;

    #[test]
    fn full_draw_category0() {
        let (mut st, i) = cat_input(0);
        let out = run(&mut st, &i);
        // the title and vanilla's 18 rows (labels, 5 sliders, 7 toggles)
        assert_eq!(count(&out, is_text), 1 + 18);
        // 4 tabs + controls, quality of life (ours), achievements, back, quit are BorderStringBig
        assert_eq!(count(&out, |d| matches!(d, OptionsDraw::BorderStringBig { .. })), 9);
        // five bars: music, sound, ambient, zoom, ui scale
        assert_eq!(count(&out, is_sprite), 5 * BAR);
        assert_eq!(count(&out, |d| matches!(d, OptionsDraw::InvBg { .. })), 3);
        assert_eq!(count(&out, is_hook), 6);
        assert!(matches!(out.draws.last(), Some(OptionsDraw::Hook(OptionsHook::DrawCursor))));
    }

    #[test]
    fn full_draw_category1() {
        let (mut st, i) = cat_input(1);
        let out = run(&mut st, &i);
        let t = texts(&out);
        // title, 14 rows
        assert_eq!(t.len(), 1 + 14);
        assert_eq!(&t[9..], &["UI.SelectHealthStyle(UI.HealthManaStyle_)", "UI.PortraitsDetailed", "UI.ShowBossLifeTextOff", "GameUI.HoverTextBoxesOff", "menu223", "UI.FlashyEffectsInterfaceOff"].map(String::from));
        assert_eq!(count(&out, is_sprite), BAR);
        assert_eq!(texts(&out)[0], "GameUI.SettingsMenu");
    }

    #[test]
    fn full_draw_category2() {
        let (mut st, i) = cat_input(2);
        let out = run(&mut st, &i);
        let t = texts(&out);
        assert_eq!(t.len(), 1 + 16);
        assert_eq!(t[16], "Show FPS Off");
        assert_eq!(t[1], "menu50");
        assert_eq!(t[2], "menu51: 1920x1080");
        assert_eq!(t[3], "menu52: 50%");
        assert_eq!(t[4], "menu247");
        assert_eq!(t[5], "UI.LightMode_");
        assert_eq!(t[12], "GameUI.WaveQuality(GameUI.QualityOff)");
        assert_eq!(count(&out, is_sprite), BAR);
    }

    #[test]
    fn full_draw_category3() {
        let (mut st, i) = cat_input(3);
        let out = run(&mut st, &i);
        let t = texts(&out);
        // the title and rows 0 to 14
        assert_eq!(t.len(), 1 + 15);
        assert_eq!(t[1], "menu64");
        assert_eq!(t[5], "");
        assert_eq!(t[6], "menu217");
        assert_eq!(t[11], "");
        assert_eq!(t[12], "menu232");
        // seven colour bars (3 + 4)
        assert_eq!(count(&out, is_sprite), 7 * BAR);
        // the written cursor colour equals the slider's colour (no event): sliders are not clamped below 0.15
        assert!(!out.events.iter().any(|e| matches!(e, E::SetOption(MenuOption::MouseColour(_)))));
        assert!(out.events.contains(&E::SetLegacyBars { h: 0.5, s: 0.5, l: 0.5, a: 1.0 }));
    }

    #[test]
    fn click_three_rows_gives_events() {
        // category 1: the quick trash row (row 12) cycles; category 2: the full screen row (0); category 3: the lock-on row (11)
        let (mut st, mut i) = cat_input(1);
        let y = |row: i32, cat: i32| 300.0 + 50.0 + (480.0 - 60.0) / (if cat >= 2 { 16.0 } else { 15.0 }) * (row + 1) as f32;
        let x = (625.0 + 670.0 * 3.0 / 4.0) as i32;
        i.mouse = [x, y(12, 1) as i32];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = run(&mut st, &i);
        assert!(out.events.contains(&E::SetOption(MenuOption::QuickTrash { disable_quick_trash: true, disable_left_shift_trash_can: false })));
        let (mut st, mut i) = cat_input(2);
        i.mouse = [x, (300.0 + 50.0 + (480.0 - 60.0 - 2.0 * 16.0) / 16.0 * 1.0) as i32];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = run(&mut st, &i);
        assert!(out.events.contains(&E::ToggleFullScreen));
        let (mut st, mut i) = cat_input(2);
        i.mouse = [x, (350.0 + (420.0 / 16.0 - 2.0) * 16.0) as i32];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = run(&mut st, &i);
        assert!(out.events.contains(&E::SetOption(MenuOption::ShowFps(true))));
        let (mut st, mut i) = cat_input(3);
        i.mouse = [x, y(11, 3) as i32];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = run(&mut st, &i);
        assert!(out.events.contains(&E::CycleLockOnMode));
        assert_eq!(st.right_hover, 11);
    }

    #[test]
    fn resolution_click_cycles_modes() {
        let (mut st, mut i) = cat_input(2);
        // row 1; offset y = (480 - 60) / 16 - 2
        let off = (480.0f32 - 60.0) / 16.0 - 2.0;
        i.mouse = [(625.0 + 670.0 * 3.0 / 4.0) as i32, (350.0 + off * 2.0) as i32];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = run(&mut st, &i);
        assert!(out.events.contains(&E::SetResolution { width: 2560, height: 1440 }));
    }

    #[test]
    fn slider_drag_cursor_hue_writes_colour() {
        // category 3, hue bar (row 1) dragged to the far right: hue 1.0, the colour and slider are written, menuMode 25
        let (mut st, mut i) = cat_input(3);
        st.right_lock = 1;
        i.mouse_left = true;
        i.mouse = [1900, (350.0 + 420.0 / 16.0 * 2.0 - 3.0) as i32];
        let out = run(&mut st, &i);
        let sl = out.events.iter().find_map(|e| match e {
            E::SetColorSlider { border: false, hsl, .. } => Some(*hsl),
            _ => None,
        });
        assert_eq!(sl.map(|h| h[0]), Some(1.0));
        assert!(out.events.iter().any(|e| matches!(e, E::SetOption(MenuOption::MouseColour(_)))));
        assert!(st.no_sound);
    }

    #[test]
    fn bg_scroll_drag_writes_both_values() {
        let (mut st, mut i) = cat_input(2);
        st.right_lock = 2;
        i.mouse_left = true;
        let off = (480.0f32 - 60.0) / 15.0 - 2.0;
        i.mouse = [1900, (350.0 + off * 3.0 - 3.0) as i32];
        let out = run(&mut st, &i);
        assert!(out.events.contains(&E::SetOption(MenuOption::BgScroll(100))));
        assert!(out.events.contains(&E::SetOption(MenuOption::CaveParallax(0.8))));
    }

    #[test]
    fn layer_returns_false_only_when_open() {
        let env = TestEnv;
        let i = input();
        let mut st = IngameOptionsState::default();
        let mut out = IngameOptionsOut::default();
        let mut c = Ctx { st: &mut st, inp: &i, env: &env, out: &mut out };
        assert!(layer(&mut c, false));
        assert!(out.draws.is_empty());
        let mut c = Ctx { st: &mut st, inp: &i, env: &env, out: &mut out };
        assert!(!layer(&mut c, true));
        assert!(matches!(out.draws[0], OptionsDraw::Hook(OptionsHook::MapOrMinimap)));
        assert!(matches!(out.draws[3], OptionsDraw::InvBg { .. }));
        assert!(matches!(out.draws.last(), Some(OptionsDraw::Hook(OptionsHook::InteractItemIcon))));
    }

    #[test]
    fn helpers() {
        assert_eq!(expected_rectangle_for_notification(2, [100.0, 50.0], [0.0, 30.0], 200), [0, 50 + 90 - 13, 200, 26]);
        let env = TestEnv;
        let mut i = input();
        i.mouse = [102, 52];
        let mut st = IngameOptionsState { can_consume_hover: true, value_position: [100.0, 60.0], ..Default::default() };
        let mut out = IngameOptionsOut::default();
        let mut c = Ctx { st: &mut st, inp: &i, env: &env, out: &mut out };
        assert!(draw_value(&mut c, "ab", 1.0, None));
        assert_eq!(st.value_position[0], 116.0);
        assert!(matches!(&out.draws[0], OptionsDraw::BorderString { color, .. } if *color == WHITE));
        // mouse over
        st.gui_hover = [0, 0, 500, 500];
        st.mouse_over_text = Some("tip".into());
        let mut out = IngameOptionsOut::default();
        let mut c = Ctx { st: &mut st, inp: &i, env: &env, out: &mut out };
        mouse_over(&mut c, true, [10.0, 10.0]);
        assert_eq!(out.events, vec![E::SetMouseTextFlag(true), E::MouseText("tip".into())]);
        assert!(st.mouse_over_text.is_none());
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;
    use crate::ingame_options::special_feature;
    use crate::ingame_options::tests::{input, TestEnv};
    use crate::ingame_options::{IngameOptionsInput, IngameOptionsOut, IngameOptionsState};

    fn run(st: &mut IngameOptionsState, inp: &IngameOptionsInput) -> IngameOptionsOut {
        let env = TestEnv;
        let mut out = IngameOptionsOut::default();
        let mut c = Ctx { st, inp, env: &env, out: &mut out };
        draw(&mut c);
        out
    }

    /// Hand values (IngameOptions.cs 371-372, 1437-1457) for 1920 x 1080, English, category 0 (the default state): origin
    /// (625, 300), size (670, 480). Tabs: vector4 = (625 + 167.5, 300 + 50) = (792.5, 350) and vector5 = (0, 380 / 9),
    /// as there is one row more than vanilla's (quality of life), so 2900 + n is at (792.5, 350 + 380 / 9 * (n + 1)) for n in 0..=8. Right column: vector6 = (625 + 502.5, 350)
    /// = (1127.5, 350) (the wide-text override is off, and category 0's -70 / +70 pairs net to zero); vector7 = (0, 420 / 18),
    /// with num13 = 17. The label rows 0, 4, 5, 8 and 9 are skipped, so the loop records 2930 + k for the 12 other rows below
    /// 17, the first at num25 = 1 (row 1, the music volume): (1127.5, 350 + 2 * 23.333...). Stored values at UI scales
    /// 1.0, 1.5 and 2.0 are the positions times the scale (LinkPointOut::stored).
    #[test]
    fn tabs_and_rows_record_their_hand_positions_at_three_ui_scales() {
        let mut st = IngameOptionsState::default();
        let out = run(&mut st, &input());
        let tabs: Vec<LinkPointOut> = out.link_points.iter().copied().filter(|p| (2900..2909).contains(&p.id)).collect();
        assert_eq!(tabs.len(), 9);
        let step = 380.0f32 / 9.0;
        for (n, p) in tabs.iter().enumerate() {
            assert_eq!(p.id, 2900 + n as i32);
            assert!((p.position[0] - 792.5).abs() < 1e-3, "{:?}", p.position);
            assert!((p.position[1] - (350.0 + step * (n as f32 + 1.0))).abs() < 1e-3, "{:?}", p.position);
        }
        // tab 2900 (n = 0): stored = position * UIScale
        for scale in [1.0f32, 1.5, 2.0] {
            let s = tabs[0].stored(scale);
            assert!((s[0] - 792.5 * scale).abs() < 1e-2 && (s[1] - (350.0 + step) * scale).abs() < 1e-2, "scale {scale}: {s:?}");
        }

        let rows: Vec<LinkPointOut> = out.link_points.iter().copied().filter(|p| (2930..2960).contains(&p.id)).collect();
        assert_eq!(rows.len(), 12);
        assert_eq!(rows[0].id, 2930);
        for i in [0usize, 4, 5, 8, 9] {
            assert!(st.skip_right_slot[i], "label row {i}");
        }
        let y = 350.0f32 + 2.0 * (420.0f32 / 18.0);
        for (scale, want_x, want_y) in [(1.0f32, 1127.5f32, y), (1.5, 1691.25, y * 1.5), (2.0, 2255.0, y * 2.0)] {
            let s = rows[0].stored(scale);
            assert!((s[0] - want_x).abs() < 1e-2 && (s[1] - want_y).abs() < 1e-2, "scale {scale}: {s:?}");
        }
        assert_eq!(out.shortcuts.first(), Some(&ShortcutsOut::IngameOptionsButtonsLeft(9)));
        assert!(out.shortcuts.contains(&ShortcutsOut::IngameOptionsButtonsRight(17)));
        assert_eq!(out.shortcuts.last(), Some(&ShortcutsOut::IngameOptionsButtonsRight(12)));
    }

    /// `if (rightHover == num14)`: the write happens only for the hovered row.
    #[test]
    fn special_feature_is_written_only_for_the_hovered_row() {
        let env = TestEnv;
        let inp = input();
        let mut st = IngameOptionsState { right_hover: 3, ..IngameOptionsState::default() };
        let mut out = IngameOptionsOut::default();
        {
            let mut c = Ctx { st: &mut st, inp: &inp, env: &env, out: &mut out };
            special_feature(&mut c, 2, 4);
            special_feature(&mut c, 3, 4);
        }
        assert_eq!(out.shortcuts, vec![ShortcutsOut::OptionsButtonSpecialFeature(4)]);
    }

    /// Ignored; the E3c dump of the options producers (`LinkPointScaleProbe3.cs` "options": the default state, 1920 x 1080, mouse at
    /// (0, 0)). Run with `TRS_LINKPOINT3_DUMP=<file> cargo test --release --lib -p trs_ui -- --ignored write_options_dump`. One
    /// fresh draw per scale (the probe calls IngameOptions.Open before each); the points sorted by id, then the Shortcuts values
    /// that the draw wrote (the last write of each name). The `[lp] scale=<s> id=<id> pos=<x>,<y>` lines match the probe's.
    #[test]
    #[ignore]
    fn write_options_dump() {
        use crate::ingame_options::{IngameOptionsOut, IngameOptionsState};
        use crate::link_points::ShortcutsOut;
        let Ok(path) = std::env::var("TRS_LINKPOINT3_DUMP") else { return };
        let mut text = String::new();
        for s in [1.0f32, 1.5, 2.0] {
            let mut st = IngameOptionsState::default();
            let out = run(&mut st, &input());
            let mut points = out.link_points.clone();
            points.sort_by_key(|p| p.id);
            for p in &points {
                let q = p.stored(s);
                text.push_str(&format!("[lp] scale={} id={} pos={},{}\n", s, p.id, q[0], q[1]));
            }
            let mut left = None;
            let mut right = None;
            let mut special = None;
            for w in &out.shortcuts {
                match *w {
                    ShortcutsOut::IngameOptionsButtonsLeft(v) => left = Some(v),
                    ShortcutsOut::IngameOptionsButtonsRight(v) => right = Some(v),
                    ShortcutsOut::OptionsButtonSpecialFeature(v) => special = Some(v),
                    _ => {}
                }
            }
            if let Some(v) = left {
                text.push_str(&format!("[lp] scale={} shortcut=INGAMEOPTIONS_BUTTONS_LEFT value={}\n", s, v));
            }
            if let Some(v) = right {
                text.push_str(&format!("[lp] scale={} shortcut=INGAMEOPTIONS_BUTTONS_RIGHT value={}\n", s, v));
            }
            if let Some(v) = special {
                text.push_str(&format!("[lp] scale={} shortcut=OPTIONS_BUTTON_SPECIALFEATURE value={}\n", s, v));
            }
            let _ = IngameOptionsOut::default();
        }
        std::fs::write(path, text).unwrap();
    }
}
