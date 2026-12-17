//! `IngameOptions.Draw` cut 2 (plan 70, 8g4a2; `IngameOptions.cs` 483-837): the rest of category 0 (ambient volume, the zoom and UI
//! scale sliders, the gameplay toggles) and category 1's first rows (item text, invasion progress, placement preview, new item
//! highlight, building grid, gamepad instructions, map border, map scale, health style, portraits). Cut 3 continues category 1
//! at its next row (`Pass::row` is 10 when this cut ends in category 1).
//!
//! Gamepad lines (`OPTIONS_BUTTON_SPECIALFEATURE`: 514, 559, 609, 808) are not ported (decision 127).

use crate::ingame_options::{
    special_feature, round_pct, Ctx, IngameOptionsEvent as E, Pass};
use crate::menu::{DoorOpeningPreference, MenuOption, PortraitPreference};

/// Continues `Draw` after cut 1. `pass.row` is the row counter of cut 1 (`num14` on the sound row for category 0).
pub fn draw_a2(c: &mut Ctx, pass: &mut Pass) {
    if c.st.category == 0 {
        category0_rest(c, pass);
    }
    if c.st.category == 1 {
        category1_first(c, pass);
    }
}

fn wrapped(c: &Ctx, f: &crate::ingame_options::Frame, text: String) -> String {
    if f.wrap {
        c.env.wrap_item_stack(&text, f.num3)
    } else {
        text
    }
}

/// Category 0, lines 483-701.
fn category0_rest(c: &mut Ctx, p: &mut Pass) {
    let s = c.inp.settings.clone();
    let num = p.f.num as f32;
    let mut row = p.row + 1; // num14++ (483)
    let f = p.f.clone();
    // ambient volume (484-515)
    let t = format!("{} {}%", c.env.menu(119), round_pct(s.ambient_volume));
    let (v, dragging) = f.slider_row(c, &t, row, None, s.ambient_volume, false);
    if dragging {
        c.out.events.push(E::SetOption(MenuOption::AmbientVolume(v)));
        c.st.no_sound = true;
    }
    f.slider_mouse_box(c, row);
    special_feature(c, row, 4);
    row += 1;
    p.f.anchor_r[0] += num;
    let f = p.f.clone();
    f.label_row(c, "", row);
    row += 1;
    let t = c.env.text("GameUI.ZoomCategory");
    f.label_row(c, &t, row);
    row += 1;
    p.f.anchor_r[0] -= num;
    let f = p.f.clone();
    // game zoom (525-561)
    let t = c.env.format("GameUI.GameZoom", &[round_pct(s.game_zoom_target), round_pct(s.game_view_zoom)]);
    let t = wrapped(c, &f, t);
    let (v, dragging) = f.slider_row(c, &t, row, Some(0.85), s.game_zoom_target - 1.0, false);
    if dragging {
        c.out.events.push(E::SetOption(MenuOption::GameZoomTarget(v + 1.0)));
    }
    f.slider_mouse_box(c, row);
    special_feature(c, row, 10);
    row += 1;
    // UI scale (562-611)
    let mut flag7 = false;
    if c.st.temporary_gui_scale_slider == -1.0 {
        c.st.temporary_gui_scale_slider = s.ui_scale_wanted;
    }
    let t = c.env.format("GameUI.UIScale", &[round_pct(c.st.temporary_gui_scale_slider), round_pct(s.ui_scale)]);
    let t = wrapped(c, &f, t);
    let perc = ((c.st.temporary_gui_scale_slider - 0.5) / 1.5).clamp(0.0, 1.0);
    let (v, dragging) = f.slider_row(c, &t, row, Some(0.75), perc, false);
    if dragging {
        let mut x = v * 1.5 + 0.5;
        x = ((x * 100.0) as i32) as f32 / 100.0;
        c.st.temporary_gui_scale_slider = x;
        c.st.temporary_gui_scale_slider_update = true;
        flag7 = true;
    }
    if !flag7 && c.st.temporary_gui_scale_slider_update && c.st.temporary_gui_scale_slider != -1.0 {
        c.out.events.push(E::SetOption(MenuOption::UiScale(c.st.temporary_gui_scale_slider)));
        c.st.temporary_gui_scale_slider_update = false;
    }
    f.slider_mouse_box(c, row);
    special_feature(c, row, 11);
    row += 1;
    p.f.anchor_r[0] += num;
    let f = p.f.clone();
    f.label_row(c, "", row);
    row += 1;
    let t = c.env.text("GameUI.Gameplay");
    f.label_row(c, &t, row);
    row += 1;
    // toggles (619-697)
    let t = if s.auto_save { c.env.menu(67) } else { c.env.menu(68) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::AutoSave(!s.auto_save)));
    }
    row += 1;
    let t = if s.auto_pause { c.env.menu(69) } else { c.env.menu(70) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::AutoPause(!s.auto_pause)));
    }
    row += 1;
    let t = c.env.text(if s.play_when_unfocused { "UI.PlayWhenUnfocusedOn" } else { "UI.PlayWhenUnfocusedOff" });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::PlayWhenUnfocused(!s.play_when_unfocused)));
    }
    row += 1;
    let t = if s.reversed_up_down_armor_set_bonuses { c.env.menu(220) } else { c.env.menu(221) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::ReversedUpDownArmorSetBonuses(!s.reversed_up_down_armor_set_bonuses)));
    }
    row += 1;
    let t = c.env.text(match s.door_opening_preference {
        DoorOpeningPreference::EnabledForEverything => "UI.SmartDoorsEnabled",
        DoorOpeningPreference::EnabledForGamepadOnly => "UI.SmartDoorsGamepad",
        DoorOpeningPreference::Disabled => "UI.SmartDoorsDisabled",
    });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::CycleDoorOpening);
    }
    row += 1;
    let t = c.env.text(if s.hover_control_hold { "UI.HoverControlSettingIsHold" } else { "UI.HoverControlSettingIsClick" });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::CycleHoverControl);
    }
    row += 1;
    let t = c.env.text(if s.auto_reuse_all_items { "UI.AutoReuseAllOn" } else { "UI.AutoReuseAllOff" });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::AutoReuseAllItems(!s.auto_reuse_all_items)));
    }
    row += 1;
    f.label_row(c, "", row);
    row += 1;
    p.row = row;
}

/// Category 1, lines 702-837. Starts the row counter at 0 (`num17`) and leaves it at the next row (10).
fn category1_first(c: &mut Ctx, p: &mut Pass) {
    let s = c.inp.settings.clone();
    let num = p.f.num as f32;
    let f = p.f.clone();
    let mut row = 0;
    let t = if s.show_item_text { c.env.menu(71) } else { c.env.menu(72) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::ShowItemText(!s.show_item_text)));
    }
    row += 1;
    let t = format!("{} {}", c.env.menu(123), c.env.menu((124 + s.invasion_progress_mode) as usize));
    if f.button_row(c, &t, row) {
        let mut m = s.invasion_progress_mode + 1;
        if m >= 3 {
            m = 0;
        }
        c.out.events.push(E::SetOption(MenuOption::InvasionProgressMode(m)));
    }
    row += 1;
    let t = if s.placement_preview { c.env.menu(128) } else { c.env.menu(129) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::PlacementPreview(!s.placement_preview)));
    }
    row += 1;
    let t = if s.highlight_new_items { c.env.inter(117) } else { c.env.inter(116) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::HighlightNewItems(!s.highlight_new_items)));
    }
    row += 1;
    let t = if s.mouse_show_building_grid { c.env.menu(229) } else { c.env.menu(230) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::MouseShowBuildingGrid(!s.mouse_show_building_grid)));
    }
    row += 1;
    let t = if s.gamepad_disable_instructions_display { c.env.menu(241) } else { c.env.menu(242) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::GamepadDisableInstructionsDisplay(!s.gamepad_disable_instructions_display)));
    }
    row += 1;
    let frame = c.env.text(&format!("UI.MinimapFrame_{}", s.minimap_frame_key));
    let t = c.env.format("UI.SelectMapBorder", &[frame]);
    if f.button_row(c, &t, row) {
        c.out.events.push(E::CycleMinimapFrame);
    }
    row += 1;
    p.f.anchor_r[0] -= num;
    let f = p.f.clone();
    // map scale (774-810)
    let t = c.env.format("GameUI.MapScale", &[round_pct(s.map_scale)]);
    let t = wrapped(c, &f, t);
    let (v, dragging) = f.slider_row(c, &t, row, Some(0.85), (s.map_scale - 0.5) / 0.5, false);
    if dragging {
        c.out.events.push(E::SetOption(MenuOption::MapScale(v * 0.5 + 0.5)));
    }
    f.slider_mouse_box(c, row);
    special_feature(c, row, 12);
    row += 1;
    p.f.anchor_r[0] += num;
    let f = p.f.clone();
    let style = c.env.text(&format!("UI.HealthManaStyle_{}", s.resource_set_key));
    let t = c.env.format("UI.SelectHealthStyle", &[style]);
    if f.button_row(c, &t, row) {
        c.out.events.push(E::CycleResourceSet);
    }
    row += 1;
    let t = c.env.text(match s.portrait_preference {
        PortraitPreference::CloseUp => "UI.PortraitsCloseUp",
        PortraitPreference::FullBodyRetro => "UI.PortraitsFullBody",
        PortraitPreference::Disabled => "UI.PortraitsDisabled",
        PortraitPreference::Detailed => "UI.PortraitsDetailed",
    });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::CycleNpcPortraitMode);
    }
    row += 1;
    p.row = row;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingame_options::tests::{input, TestEnv};
    use crate::ingame_options::{IngameOptionsOut, IngameOptionsState, OptionsDraw};
    use crate::ingame_options_a::draw_a1;

    fn run(st: &mut IngameOptionsState, inp: &crate::ingame_options::IngameOptionsInput) -> (IngameOptionsOut, Pass) {
        let env = TestEnv;
        let mut out = IngameOptionsOut::default();
        let mut c = Ctx { st, inp, env: &env, out: &mut out };
        let mut pass = draw_a1(&mut c);
        draw_a2(&mut c, &mut pass);
        (out, pass)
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

    #[test]
    fn category0_rows_and_labels() {
        let mut st = IngameOptionsState::default();
        let (out, pass) = run(&mut st, &input());
        let t = texts(&out);
        assert_eq!(t[0], "GameUI.SettingsMenu");
        assert_eq!(&t[1..4], &["menu65", "menu99 50%", "menu98 100%"]);
        assert_eq!(t[4], "menu119 25%");
        assert_eq!(t[10], "GameUI.Gameplay");
        assert_eq!(t[t.len() - 1], "");
        assert_eq!(pass.row, 18);
        assert_eq!(out.draws.iter().filter(|d| matches!(d, OptionsDraw::InvBg { .. })).count(), 3);
        // the panel: 1920 x 1080, so the top left is (625, 300) and the box is 710 x 520 from (605, 280)
        assert_eq!(out.draws[0], OptionsDraw::InvBg { rect: [605, 280, 710, 520], color: [22, 10, 62, 174] });
        assert_eq!(st.gui_hover, [605, 280, 710, 520]);
        assert!(st.skip_right_slot[0] && st.skip_right_slot[4] && st.skip_right_slot[17]);
        assert!(!st.skip_right_slot[10]);
    }

    #[test]
    fn tab_click_selects_category_and_plays_sound() {
        let mut st = IngameOptionsState::default();
        // the "menu210" tab centre: anchor (625 + 167.5, 300 + 50), offset y 380 / 8 = 47.5, tab 1 at 1 + 1 rows
        let mut i = input();
        i.mouse = [792, 300 + 50 + 95];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let (out, _) = run(&mut st, &i);
        assert_eq!(st.category, 1);
        assert_eq!(st.left_hover, 1);
        assert!(out.events.contains(&E::PlaySound(10)));
        // the next frame draws category 1
        let mut i2 = input();
        i2.mouse = [0, 0];
        let (out2, pass2) = run(&mut st, &i2);
        let t = texts(&out2);
        assert!(t.contains(&"menu72".to_string()));
        assert_eq!(pass2.row, 10);
    }

    #[test]
    fn toggle_click_is_an_event() {
        let mut st = IngameOptionsState::default();
        st.category = 1;
        st.right_scale = [1.0; 20];
        let mut i = input();
        // row 0 of category 1: anchor (625 + 502.5, 350), offset y 380... / 15 = 24.0 (vector7.y = (480 - 60) / 15 = 28)
        let y = 300.0 + 50.0 + 28.0;
        i.mouse = [(625.0 + 670.0 * 3.0 / 4.0) as i32, y as i32];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let (out, _) = run(&mut st, &i);
        assert!(out.events.contains(&E::SetOption(MenuOption::ShowItemText(true))));
        assert_eq!(st.right_hover, 0);
    }

    #[test]
    fn volume_bar_drag_emits_value() {
        let mut st = IngameOptionsState::default();
        st.right_lock = 1;
        let mut i = input();
        i.mouse_left = true;
        // far right of the bar: the value is clamped to 1 when the mouse is right of the bar
        i.mouse = [1900, 300 + 50 + 28 * 2];
        let (out, _) = run(&mut st, &i);
        assert!(out.events.iter().any(|e| matches!(e, E::SetOption(MenuOption::MusicVolume(v)) if *v == 1.0)));
    }

    #[test]
    fn ui_scale_slider_applies_on_release() {
        let mut st = IngameOptionsState::default();
        st.temporary_gui_scale_slider = 1.25;
        st.temporary_gui_scale_slider_update = true;
        let (out, _) = run(&mut st, &input());
        assert!(out.events.contains(&E::SetOption(MenuOption::UiScale(1.25))));
        assert!(!st.temporary_gui_scale_slider_update);
    }
}
