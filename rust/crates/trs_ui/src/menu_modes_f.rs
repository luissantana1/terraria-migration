//! The main menu's modes, part 6 (plan 70, 8g1f): the settings screen (11) and its three sub-pages, gameplay (112), interface
//! (1112) and video (1111). `Main.cs` 50816-51210, in vanilla's else-if order, inside the `menuMode != 4` guard.
//!
//! The settings VALUES are caller inputs ([`crate::menu::MenuSettings`], decision 128; `config.json` keys, decision 130). Every
//! click is an out event that carries the new value ([`MenuOption`]) or a host cycle ([`MenuEvent::CycleMinimapFrame`] and the
//! like); the next frame reads the value back from the caller. Rebinding the controls is step 9 and is not here. Every mode
//! change, sound and host write is a [`MenuEvent`].
//!
//! The video page's row 8 is the gamepad "disable instructions" setting (`GamepadDisableInstructionsDisplay`, interface row 5):
//! it is a plain setting row and is kept (decision 127 drops only the gamepad link points, not settings).

use crate::menu::{mode, FrameCtx, MenuEvent, MenuOption, PortraitPreference};
use crate::menu_flow::hit;

/// The run of this part's branches. Returns `false` when the mode is not one of them.
pub(crate) fn run(ctx: &mut FrameCtx) -> bool {
    let m = ctx.state.menu_mode;
    if m == mode::SETTINGS {
        settings(ctx);
    } else if m == mode::SETTINGS_GAMEPLAY {
        gameplay(ctx);
    } else if m == mode::SETTINGS_INTERFACE {
        interface(ctx);
    } else if m == mode::SETTINGS_VIDEO {
        video(ctx);
    } else {
        return false;
    }
    true
}

/// `Main.cs` 50816-50890: mode 11, the settings screen. Rows 0 to 6 open the pages (rows 3 and 5 are the pages 26 and 1127 of
/// other parts); row 7 is ours, the quality of life page, and vanilla's back row is one lower: row 8 returns to the main menu (0) and saves the settings.
fn settings(ctx: &mut FrameCtx) {
    ctx.items.y_start = 210;
    ctx.items.spacing = 37;
    ctx.items.count = 9;
    ctx.item(8).y_offset = 8;
    for i in 0..9 {
        ctx.item(i).scale = 0.75;
    }

    // (row, Lang.menu index, sound, next mode) for the page rows. Row 3 uses sound 11 (vanilla's back-like sound).
    let pages: [(usize, usize, i32, i32); 7] = [
        (0, 114, 10, mode::SETTINGS_GAMEPLAY),
        (1, 210, 10, mode::SETTINGS_INTERFACE),
        (2, 63, 10, mode::SETTINGS_VIDEO),
        (3, 65, 11, 26),
        (4, 218, 10, 1125),
        (5, 219, 10, 1127),
        (6, 103, 10, 1213),
    ];
    for (row, text, sound, target) in pages {
        let t = ctx.menu(text);
        ctx.item(row).text = Some(t);
        if ctx.state.selected_menu == row as i32 {
            ctx.sound(sound);
            ctx.set_mode(target);
        }
    }
    // Ours (user, 2026-12-30).
    ctx.item(7).text = Some("Quality of Life".into());
    if ctx.state.selected_menu == 7 {
        ctx.sound(10);
        ctx.set_mode(mode::MENU_UI_STATE);
        ctx.events.push(MenuEvent::OpenMenuUiScreen("quality_of_life"));
    }
    let t = ctx.menu(5);
    ctx.item(8).text = Some(t);
    if hit(ctx, 8) {
        ctx.sound(11);
        ctx.set_mode(mode::MAIN);
        ctx.events.push(MenuEvent::SaveSettings);
    }
}

/// `Main.cs` 50891-50960: mode 112, the gameplay settings: auto save, auto pause, the map, the password's hiding, play when
/// unfocused. Row 5 is ours (the splash at the start, user 2026-12-27); vanilla's back row is one lower, 6, and returns to 11 with
/// sound 11.
fn gameplay(ctx: &mut FrameCtx) {
    ctx.items.y_start = 250;
    ctx.items.spacing = 52;
    ctx.items.count = 7;
    ctx.item(6).y_offset = 18;
    for i in 0..7 {
        ctx.item(i).scale = 0.78;
    }
    let s = ctx.input.settings.clone();
    let sel = ctx.state.selected_menu;

    let t = ctx.menu(if s.auto_save { 67 } else { 68 });
    ctx.item(0).text = Some(t);
    if sel == 0 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::AutoSave(!s.auto_save)));
    }

    let t = ctx.menu(if s.auto_pause { 69 } else { 70 });
    ctx.item(1).text = Some(t);
    if sel == 1 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::AutoPause(!s.auto_pause)));
    }

    let t = ctx.menu(if s.map_enabled { 112 } else { 113 });
    ctx.item(2).text = Some(t);
    if sel == 2 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::MapEnabled(!s.map_enabled)));
    }

    let hide = ctx.input.hide_password;
    let t = ctx.menu(if hide { 212 } else { 211 });
    ctx.item(3).text = Some(t);
    if sel == 3 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::HidePassword(!hide)));
    }

    let key = if s.play_when_unfocused { "UI.PlayWhenUnfocusedOn" } else { "UI.PlayWhenUnfocusedOff" };
    let t = ctx.lang(key);
    ctx.item(4).text = Some(t);
    if sel == 4 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::PlayWhenUnfocused(!s.play_when_unfocused)));
    }

    // Not in vanilla's language files: English only.
    ctx.item(5).text = Some(if s.skip_splash { "Splash Screen Off" } else { "Splash Screen On" }.to_string());
    if sel == 5 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::SkipSplash(!s.skip_splash)));
    }

    let t = ctx.menu(5);
    ctx.item(6).text = Some(t);
    if hit(ctx, 6) {
        ctx.set_mode(mode::SETTINGS);
        ctx.sound(11);
    }
}

/// `Main.cs` 50961-51103: mode 1112, the interface settings. Row 11 (back) returns to 11 with sound 11. Rows 6 to 9 are the
/// minimap frame, the health and mana style, the portrait option and the boss life text: they cycle on the host (no sound, or
/// the portrait's sound 12, as vanilla).
fn interface(ctx: &mut FrameCtx) {
    ctx.items.y_start = 210;
    ctx.items.spacing = 28;
    ctx.items.count = 12;
    ctx.item(11).y_offset = 16;
    for i in 0..12 {
        ctx.item(i).scale = 0.6;
    }
    let s = ctx.input.settings.clone();
    let sel = ctx.state.selected_menu;

    let t = ctx.menu(if s.show_item_text { 71 } else { 72 });
    ctx.item(0).text = Some(t);
    if sel == 0 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::ShowItemText(!s.show_item_text)));
    }

    // Invasion progress: `Lang.menu[123] + " " + Lang.menu[124 + mode]`, the mode cycles 0 to 2.
    let index = (124 + s.invasion_progress_mode).max(124) as usize;
    let t = format!("{} {}", ctx.menu(123), ctx.menu(index));
    ctx.item(1).text = Some(t);
    if sel == 1 {
        ctx.sound(12);
        let mut next = s.invasion_progress_mode + 1;
        if next >= 3 {
            next = 0;
        }
        ctx.events.push(MenuEvent::SetOption(MenuOption::InvasionProgressMode(next)));
    }

    let t = ctx.menu(if s.placement_preview { 128 } else { 129 });
    ctx.item(2).text = Some(t);
    if sel == 2 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::PlacementPreview(!s.placement_preview)));
    }

    let t = ctx.lang(if s.highlight_new_items { "Lang.inter[117]" } else { "Lang.inter[116]" });
    ctx.item(3).text = Some(t);
    if sel == 3 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::HighlightNewItems(!s.highlight_new_items)));
    }

    let t = ctx.menu(if s.mouse_show_building_grid { 229 } else { 230 });
    ctx.item(4).text = Some(t);
    if sel == 4 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::MouseShowBuildingGrid(!s.mouse_show_building_grid)));
    }

    let t = ctx.menu(if s.gamepad_disable_instructions_display { 241 } else { 242 });
    ctx.item(5).text = Some(t);
    if sel == 5 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::GamepadDisableInstructionsDisplay(!s.gamepad_disable_instructions_display)));
    }

    // Minimap frame: `Language.GetTextValue("UI.SelectMapBorder", GetTextValue("UI.MinimapFrame_" + key))`.
    let frame_name = ctx.lang(&format!("UI.MinimapFrame_{}", s.minimap_frame_key));
    let t = ctx.lang("UI.SelectMapBorder").replace("{0}", &frame_name);
    ctx.item(6).text = Some(t);
    if sel == 6 {
        ctx.events.push(MenuEvent::CycleMinimapFrame);
    }

    // Health and mana style: the same shape with "UI.HealthManaStyle_" and "UI.SelectHealthStyle".
    let set_name = ctx.lang(&format!("UI.HealthManaStyle_{}", s.resource_set_key));
    let t = ctx.lang("UI.SelectHealthStyle").replace("{0}", &set_name);
    ctx.item(7).text = Some(t);
    if sel == 7 {
        ctx.events.push(MenuEvent::CycleResourceSet);
    }

    let key = match s.portrait_preference {
        PortraitPreference::CloseUp => "UI.PortraitsCloseUp",
        PortraitPreference::FullBodyRetro => "UI.PortraitsFullBody",
        PortraitPreference::Disabled => "UI.PortraitsDisabled",
        PortraitPreference::Detailed => "UI.PortraitsDetailed",
    };
    let t = ctx.lang(key);
    ctx.item(8).text = Some(t);
    if sel == 8 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::CycleNpcPortraitMode);
    }

    let t = ctx.lang(if s.boss_life_text { "UI.ShowBossLifeTextOn" } else { "UI.ShowBossLifeTextOff" });
    ctx.item(9).text = Some(t);
    if sel == 9 {
        ctx.events.push(MenuEvent::ToggleBossLifeText);
    }

    let t = ctx.lang(if s.flashy_effects_interface { "UI.FlashyEffectsInterfaceOn" } else { "UI.FlashyEffectsInterfaceOff" });
    ctx.item(10).text = Some(t);
    if sel == 10 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::FlashyEffectsInterface(!s.flashy_effects_interface)));
    }

    let t = ctx.menu(5);
    ctx.item(11).text = Some(t);
    if hit(ctx, 11) {
        ctx.set_mode(mode::SETTINGS);
        ctx.sound(11);
    }
}

/// The row of [`MenuSettings::show_fps`], here and in the game's window. Not in vanilla's language files: English only.
pub fn show_fps_label(on: bool) -> String {
    if on { "Show FPS On" } else { "Show FPS Off" }.to_string()
}

/// `Main.cs` 51104-51210: mode 1111, the video settings. Row 9 opens the effects page (2008, another part); row 10 is ours; row 11 (back)
/// saves the settings and returns to 11. The background scroll `bgScroll` is written each frame from `caveParallax`
/// (`Math.Round`, ties to even, as vanilla).
fn video(ctx: &mut FrameCtx) {
    let scroll = (((1.0f32 - ctx.input.cave_parallax) * 500.0f32) as f64).round_ties_even() as i32;
    ctx.events.push(MenuEvent::SetBgScroll(scroll));

    ctx.items.y_start = 186;
    ctx.items.spacing = 30;
    ctx.items.count = 12;
    ctx.item(11).y_offset = 8;
    for i in 0..11 {
        ctx.item(i).scale = 0.6;
    }
    let s = ctx.input.settings.clone();
    let sel = ctx.state.selected_menu;

    let t = ctx.menu(51);
    ctx.item(0).text = Some(t);
    if sel == 0 {
        ctx.sound(10);
        ctx.set_mode(111);
    }

    let t = ctx.menu(52);
    ctx.item(1).text = Some(t);
    if sel == 1 {
        ctx.sound(11);
        ctx.set_mode(28);
    }

    let index = (247 + s.frame_skip_mode).max(0) as usize;
    let t = ctx.menu(index);
    ctx.item(2).text = Some(t);
    if sel == 2 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::CycleFrameSkipMode);
    }

    let t = ctx.lang(&format!("UI.LightMode_{}", s.light_mode_key));
    ctx.item(3).text = Some(t);
    if sel == 3 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::NextLightMode);
    }

    let t = ctx.menu(match s.qa_style {
        0 => 59,
        1 => 60,
        2 => 61,
        _ => 62,
    });
    ctx.item(4).text = Some(t);
    if sel == 4 {
        ctx.sound(12);
        let mut next = s.qa_style + 1;
        if next > 3 {
            next = 0;
        }
        ctx.events.push(MenuEvent::SetOption(MenuOption::QaStyle(next)));
    }

    let t = ctx.menu(if s.background_enabled { 100 } else { 101 });
    ctx.item(5).text = Some(t);
    if sel == 5 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::BackgroundEnabled(!s.background_enabled)));
    }

    let t = ctx.menu(if s.child_safety_disabled { 132 } else { 133 });
    ctx.item(6).text = Some(t);
    if sel == 6 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::ChildSafetyDisabled(!s.child_safety_disabled)));
    }

    let t = ctx.menu(if s.miners_wobble { 250 } else { 251 });
    ctx.item(7).text = Some(t);
    if sel == 7 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::MinersWobble(!s.miners_wobble)));
    }

    let t = ctx.lang(if s.tiles_sway_in_wind { "UI.TilesSwayInWindOn" } else { "UI.TilesSwayInWindOff" });
    ctx.item(8).text = Some(t);
    if sel == 8 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::TilesSwayInWind(!s.tiles_sway_in_wind)));
    }

    let t = ctx.lang("UI.Effects");
    ctx.item(9).text = Some(t);
    if sel == 9 {
        ctx.sound(11);
        ctx.set_mode(2008);
    }

    ctx.item(10).text = Some(show_fps_label(s.show_fps));
    if sel == 10 {
        ctx.sound(12);
        ctx.events.push(MenuEvent::SetOption(MenuOption::ShowFps(!s.show_fps)));
    }

    let t = ctx.menu(5);
    ctx.item(11).text = Some(t);
    if hit(ctx, 11) {
        ctx.sound(11);
        ctx.events.push(MenuEvent::SaveSettings);
        ctx.set_mode(mode::SETTINGS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::tests::{input, TestRng};
    use crate::menu::{menu_frame, MenuFrame, MenuInput, MenuSettings, MenuState};

    fn run_at(state: &mut MenuState, i: &MenuInput, mode_value: i32, selected: i32, back: bool) -> MenuFrame {
        state.menu_mode = mode_value;
        state.selected_menu = selected;
        let mut i = i.clone();
        i.back_button_in_use = back;
        menu_frame(state, &i, &mut TestRng::default())
    }

    fn keyed() -> MenuInput {
        let mut i = input();
        for (k, v) in [
            ("UI.PlayWhenUnfocusedOn", "Play unfocused: on"),
            ("UI.PlayWhenUnfocusedOff", "Play unfocused: off"),
            ("UI.TilesSwayInWindOn", "Sway: on"),
            ("UI.TilesSwayInWindOff", "Sway: off"),
            ("UI.Effects", "Effects"),
            ("UI.SelectMapBorder", "Border: {0}"),
            ("UI.MinimapFrame_Default", "Default"),
            ("UI.SelectHealthStyle", "Style: {0}"),
            ("UI.HealthManaStyle_Classic", "Classic"),
            ("UI.PortraitsCloseUp", "Close up"),
            ("UI.PortraitsDetailed", "Detailed"),
            ("UI.ShowBossLifeTextOn", "Boss text on"),
            ("UI.ShowBossLifeTextOff", "Boss text off"),
            ("UI.FlashyEffectsInterfaceOn", "Flashy on"),
            ("UI.FlashyEffectsInterfaceOff", "Flashy off"),
            ("UI.LightMode_Default", "Light: default"),
            ("Lang.inter[116]", "Mark new: off"),
            ("Lang.inter[117]", "Mark new: on"),
        ] {
            i.text.keys.insert(k.into(), v.into());
        }
        for (k, v) in [(123, "Invasion"), (124, "Stage 0"), (125, "Stage 1"), (126, "Stage 2"), (247, "Skip 0"), (67, "Auto save: on"), (68, "Auto save: off"), (211, "Show password"), (212, "Hide password"), (51, "Video page 1"), (52, "Back a page")] {
            i.text.menu.insert(k, v.into());
        }
        i
    }

    #[test]
    fn settings_rows_open_the_pages_and_back_saves() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS, 0, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(112)));
        assert!(f.events.contains(&MenuEvent::PlaySound(10)));
        assert_eq!(f.chain_count, 9);
        assert_eq!(f.items.spacing, 37);

        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS, 7, false);
        assert!(f.events.contains(&MenuEvent::OpenMenuUiScreen("quality_of_life")));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS, 3, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(26)));
        assert!(f.events.contains(&MenuEvent::PlaySound(11)));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS, 8, true);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(0)));
        assert!(f.events.contains(&MenuEvent::SaveSettings));
        assert!(f.events.contains(&MenuEvent::PlaySound(11)));
    }

    #[test]
    fn gameplay_toggles_send_the_new_value_and_back_returns_to_settings() {
        let mut i = keyed();
        i.settings = MenuSettings { auto_save: true, ..MenuSettings::default() };
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::SETTINGS_GAMEPLAY, 0, false);
        assert!(f.events.contains(&MenuEvent::SetOption(MenuOption::AutoSave(false))));
        assert!(f.events.contains(&MenuEvent::PlaySound(12)));
        assert_eq!(f.items.items[0].text.as_deref(), Some("Auto save: on"), "the label shows the value before the click");

        let mut i = keyed();
        i.hide_password = true;
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::SETTINGS_GAMEPLAY, 3, false);
        assert!(f.events.contains(&MenuEvent::SetOption(MenuOption::HidePassword(false))));
        assert_eq!(f.items.items[3].text.as_deref(), Some("Hide password"));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS_GAMEPLAY, 5, false);
        assert!(f.events.contains(&MenuEvent::SetOption(MenuOption::SkipSplash(true))));
        assert_eq!(f.items.items[5].text.as_deref(), Some("Splash Screen On"));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS_GAMEPLAY, 6, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(11)));
        assert_eq!(f.items.items[6].y_offset, 18);
    }

    #[test]
    fn interface_invasion_mode_cycles_and_labels_follow_the_value() {
        let mut i = keyed();
        i.settings.invasion_progress_mode = 2;
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::SETTINGS_INTERFACE, 1, false);
        assert!(f.events.contains(&MenuEvent::SetOption(MenuOption::InvasionProgressMode(0))));
        assert_eq!(f.items.items[1].text.as_deref(), Some("Invasion Stage 2"));
        assert_eq!(f.items.count, 12);
        assert_eq!(f.items.items[11].y_offset, 16);
    }

    #[test]
    fn interface_host_cycles_send_events_without_a_sound() {
        let mut i = keyed();
        i.settings.minimap_frame_key = "Default".into();
        i.settings.resource_set_key = "Classic".into();
        i.settings.boss_life_text = false;
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::SETTINGS_INTERFACE, 6, false);
        assert!(f.events.contains(&MenuEvent::CycleMinimapFrame));
        assert!(!f.events.iter().any(|e| matches!(e, MenuEvent::PlaySound(_))));
        assert_eq!(f.items.items[6].text.as_deref(), Some("Border: Default"));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::SETTINGS_INTERFACE, 7, false);
        assert!(f.events.contains(&MenuEvent::CycleResourceSet));
        assert_eq!(f.items.items[7].text.as_deref(), Some("Style: Classic"));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::SETTINGS_INTERFACE, 9, false);
        assert!(f.events.contains(&MenuEvent::ToggleBossLifeText));
        assert_eq!(f.items.items[9].text.as_deref(), Some("Boss text off"));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::SETTINGS_INTERFACE, 8, false);
        assert!(f.events.contains(&MenuEvent::CycleNpcPortraitMode));
        assert!(f.events.contains(&MenuEvent::PlaySound(12)));
        assert_eq!(f.items.items[8].text.as_deref(), Some("Detailed"));
    }

    #[test]
    fn interface_back_returns_to_settings() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS_INTERFACE, -1, true);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(11)));
        assert!(f.events.contains(&MenuEvent::PlaySound(11)));
    }

    #[test]
    fn video_writes_the_background_scroll_each_frame() {
        let mut i = keyed();
        i.cave_parallax = 0.25;
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::SETTINGS_VIDEO, -1, false);
        assert!(f.events.contains(&MenuEvent::SetBgScroll(375)));
        assert_eq!(f.items.count, 12);
        assert_eq!(f.items.items[11].y_offset, 8);
        assert_eq!(f.items.items[0].text.as_deref(), Some("Video page 1"));
    }

    #[test]
    fn video_qa_style_wraps_after_three_and_frame_skip_cycles_on_the_host() {
        let mut i = keyed();
        i.settings.qa_style = 3;
        let mut s = MenuState::default();
        let f = run_at(&mut s, &i, mode::SETTINGS_VIDEO, 4, false);
        assert!(f.events.contains(&MenuEvent::SetOption(MenuOption::QaStyle(0))));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS_VIDEO, 2, false);
        assert!(f.events.contains(&MenuEvent::CycleFrameSkipMode));
        assert!(f.events.contains(&MenuEvent::PlaySound(12)));
        assert_eq!(f.items.items[2].text.as_deref(), Some("Skip 0"));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS_VIDEO, 3, false);
        assert!(f.events.contains(&MenuEvent::NextLightMode));
    }

    #[test]
    fn video_effects_row_opens_the_effects_page_and_back_saves() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS_VIDEO, 9, false);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(2008)));
        assert!(f.events.contains(&MenuEvent::PlaySound(11)));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS_VIDEO, 10, false);
        assert!(f.events.contains(&MenuEvent::SetOption(MenuOption::ShowFps(true))));
        assert_eq!(f.items.items[10].text.as_deref(), Some("Show FPS Off"));

        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS_VIDEO, 11, false);
        assert!(f.events.contains(&MenuEvent::SaveSettings));
        assert!(f.events.contains(&MenuEvent::SetMenuMode(11)));
        assert_eq!(f.items.items[11].text.as_deref(), Some("Back"));
    }

    /// The Settings page's Controls row (row 5, Lang.menu 219, sound 10) opens the controls page (1127) on the title, the same as
    /// vanilla's `Main.cs` 50816-50890 (plan 72, 10a.9 item 4); the page's row 2 then opens the Controls screen.
    #[test]
    fn the_settings_page_controls_row_opens_the_controls_page() {
        let mut s = MenuState::default();
        let f = run_at(&mut s, &keyed(), mode::SETTINGS, 5, false);
        assert!(f.events.iter().any(|e| *e == MenuEvent::SetMenuMode(mode::SETTINGS_CONTROLS)), "the page is set");
        assert!(f.events.iter().any(|e| *e == MenuEvent::PlaySound(10)));
    }
}
