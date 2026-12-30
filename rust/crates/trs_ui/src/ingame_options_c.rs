//! `IngameOptions.Draw` cut 3 (plan 70, 8g4a3; `IngameOptions.cs` 838-1220): the rest of category 1 (boss life text, tooltip
//! boxes, trash can, flashy interface), all of category 2 (the video page: full screen, resolution, background scroll, frame
//! skip, light mode, the effect toggles) and the first half of category 3 (the cursor page: the cursor colour's three HSL bars
//! and the write of `Main.mouseColor`). `Pass::row` on entry is the row counter of cut 2 (10 in category 1); in category 3 the
//! cut ends with `Pass::row` = 4 (`num22` after the three bars) and `anchor_r.x` still reduced by `num23`, as vanilla's
//! `vector6` is when line 1221 runs. Cut 4 (`ingame_options_d.rs`) continues.
//!
//! Gamepad lines (`OPTIONS_BUTTON_SPECIALFEATURE`: 889, 971, 1136 and the like) are not ported (decision 127).

use crate::ingame_options::{
    special_feature, ColorSliders, Ctx, Frame, IngameOptionsEvent as E, Pass};
use crate::menu::MenuOption;
use crate::menu::Rgba;
use trs_present::npc_draw::hsl_to_rgb;

/// Continues `Draw` after cut 2.
pub fn draw_a3(c: &mut Ctx, pass: &mut Pass) {
    if c.st.category == 1 {
        category1_rest(c, pass);
    }
    if c.st.category == 2 {
        category2(c, pass);
    }
    if c.st.category == 3 {
        category3_colour(c, pass);
    }
}

/// Category 1, lines 838-897 (`num17` 10 to 13).
fn category1_rest(c: &mut Ctx, p: &mut Pass) {
    let s = c.inp.settings.clone();
    let f = p.f.clone();
    let mut row = p.row;
    let t = c.env.text(if s.boss_life_text { "UI.ShowBossLifeTextOn" } else { "UI.ShowBossLifeTextOff" });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::BossLifeText(!s.boss_life_text)));
    }
    row += 1;
    let t = c.env.text(if s.opaque_box_behind_tooltips { "GameUI.HoverTextBoxesOn" } else { "GameUI.HoverTextBoxesOff" });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::OpaqueBoxBehindTooltips(!s.opaque_box_behind_tooltips)));
    }
    row += 1;
    let t = if s.disable_quick_trash {
        c.env.menu(253)
    } else if s.disable_left_shift_trash_can {
        c.env.menu(224)
    } else {
        c.env.menu(223)
    };
    if f.button_row(c, &t, row) {
        // DisableQuickTrash -> left shift only; left shift only -> none; none -> quick trash.
        let (quick, left) = if s.disable_quick_trash {
            (false, true)
        } else if s.disable_left_shift_trash_can {
            (false, false)
        } else {
            (true, false)
        };
        c.out.events.push(E::SetOption(MenuOption::QuickTrash { disable_quick_trash: quick, disable_left_shift_trash_can: left }));
    }
    row += 1;
    let t = c.env.text(if s.flashy_effects_interface { "UI.FlashyEffectsInterfaceOn" } else { "UI.FlashyEffectsInterfaceOff" });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::FlashyEffectsInterface(!s.flashy_effects_interface)));
    }
    row += 1;
    p.row = row;
}

/// `GameUI.<name>` with the `GameUI.Enabled` or `GameUI.Disabled` argument (the effect rows' label shape).
fn enabled_label(c: &Ctx, key: &str, on: bool) -> String {
    let arg = c.env.text(if on { "GameUI.Enabled" } else { "GameUI.Disabled" });
    c.env.format(key, &[arg])
}

/// Category 2, lines 899-1091 (`num19` 0 to 14), and a row of ours.
fn category2(c: &mut Ctx, p: &mut Pass) {
    let s = c.inp.settings.clone();
    let num = p.f.num as f32;
    let f = p.f.clone();
    let mut row = 0;
    // full screen (899-911)
    let t = if c.inp.is_full_screen { c.env.menu(49) } else { c.env.menu(50) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::ToggleFullScreen);
    }
    row += 1;
    // resolution (912-938)
    let pending = c.inp.pending_resolution;
    let t = format!("{}: {}x{}", c.env.menu(51), pending[0], pending[1]);
    if f.button_row(c, &t, row) {
        let modes = &c.inp.display_modes;
        let mut idx = 0;
        for (m, mode) in modes.iter().enumerate() {
            if mode[0] == pending[0] && mode[1] == pending[1] {
                idx = m;
                break;
            }
        }
        idx += 1;
        if idx >= modes.len() {
            idx = 0;
        }
        // an empty mode list has no `displayWidth[0]` to read here: nothing is written (vanilla's array is never empty)
        if let Some(m) = modes.get(idx) {
            c.out.events.push(E::SetResolution { width: m[0], height: m[1] });
        }
    }
    row += 1;
    // background scroll (939-977)
    p.f.anchor_r[0] -= num;
    let f = p.f.clone();
    let t = format!("{}: {}%", c.env.menu(52), c.inp.bg_scroll);
    let (v, dragging) = f.slider_row(c, &t, row, None, c.inp.bg_scroll as f32 / 100.0, true);
    if dragging {
        let scroll = (v * 100.0) as i32;
        c.out.events.push(E::SetOption(MenuOption::BgScroll(scroll)));
        c.out.events.push(E::SetOption(MenuOption::CaveParallax(1.0 - scroll as f32 / 500.0)));
    }
    f.slider_mouse_box(c, row);
    special_feature(c, row, 1);
    row += 1;
    p.f.anchor_r[0] += num;
    let f = p.f.clone();
    // frame skip, light mode, qa style, background, child safety (978-1033)
    let t = c.env.menu((247 + s.frame_skip_mode) as usize);
    if f.button_row(c, &t, row) {
        c.out.events.push(E::CycleFrameSkipMode);
    }
    row += 1;
    let t = c.env.text(&format!("UI.LightMode_{}", s.light_mode_key));
    if f.button_row(c, &t, row) {
        c.out.events.push(E::NextLightMode);
    }
    row += 1;
    let t = c.env.menu((59 + s.qa_style) as usize);
    if f.button_row(c, &t, row) {
        let mut q = s.qa_style + 1;
        if q > 3 {
            q = 0;
        }
        c.out.events.push(E::SetOption(MenuOption::QaStyle(q)));
    }
    row += 1;
    let t = if s.background_enabled { c.env.menu(100) } else { c.env.menu(101) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::BackgroundEnabled(!s.background_enabled)));
    }
    row += 1;
    let t = if s.child_safety_disabled { c.env.menu(132) } else { c.env.menu(133) };
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::ChildSafetyDisabled(!s.child_safety_disabled)));
    }
    row += 1;
    // the effect toggles (1034-1091)
    let t = enabled_label(c, "GameUI.ForegroundSunlightEffects", s.foreground_sunlight_effects);
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::ForegroundSunlightEffects(!s.foreground_sunlight_effects)));
    }
    row += 1;
    let t = enabled_label(c, "GameUI.HeatDistortion", s.use_heat_distortion);
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::UseHeatDistortion(!s.use_heat_distortion)));
    }
    row += 1;
    let t = enabled_label(c, "GameUI.StormEffects", s.use_storm_effects);
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::UseStormEffects(!s.use_storm_effects)));
    }
    row += 1;
    let quality = c.env.text(match s.wave_quality {
        1 => "GameUI.QualityLow",
        2 => "GameUI.QualityMedium",
        3 => "GameUI.QualityHigh",
        _ => "GameUI.QualityOff",
    });
    let t = c.env.format("GameUI.WaveQuality", &[quality]);
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::WaveQuality((s.wave_quality + 1) % 4)));
    }
    row += 1;
    let t = c.env.text(if s.tiles_sway_in_wind { "UI.TilesSwayInWindOn" } else { "UI.TilesSwayInWindOff" });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::TilesSwayInWind(!s.tiles_sway_in_wind)));
    }
    row += 1;
    let t = enabled_label(c, "GameUI.ScreenShake", s.use_screen_shake);
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::UseScreenShake(!s.use_screen_shake)));
    }
    row += 1;
    let t = c.env.text(if s.flashy_effects_world { "UI.FlashyEffectsWorldOn" } else { "UI.FlashyEffectsWorldOff" });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::FlashyEffectsWorld(!s.flashy_effects_world)));
    }
    row += 1;
    // Ours.
    if f.button_row(c, &crate::menu_modes_f::show_fps_label(s.show_fps), row) {
        c.out.events.push(E::SetOption(MenuOption::ShowFps(!s.show_fps)));
    }
    row += 1;
    p.row = row;
}

/// `DelegateMethods.ColorLerp_HSL_H`, `_S`, `_L` (the bars' colour methods; `v3_1` is the vector the bar was started with).
pub fn lerp_hsl_h(percent: f32) -> Rgba {
    hsl_to_rgb(percent, 1.0, 0.5)
}
pub fn lerp_hsl_s(v: [f32; 3], percent: f32) -> Rgba {
    hsl_to_rgb(v[0], percent, v[2])
}
pub fn lerp_hsl_l(v: [f32; 3], percent: f32) -> Rgba {
    hsl_to_rgb(v[0], v[1], 0.15 + 0.85 * percent)
}

/// One HSL bar of the cursor page: the row, the bar's value and the vanilla writes of a drag. `mode` is the `Main.menuMode` the
/// bar writes while hovered (25 for the cursor colour, 252 for the border colour). Returns the dragged value (`x`) if dragging.
pub fn hsl_bar(c: &mut Ctx, f: &Frame, row: i32, num2: f32, perc: f32, lerp: &dyn Fn(f32) -> Rgba, mode: i32) -> Option<f32> {
    let (x, dragging) = f.bar_row(c, row, num2, perc, lerp);
    let mut out = None;
    if dragging {
        c.st.no_sound = true;
        out = Some(x);
    }
    f.slider_mouse_box(c, row);
    if c.st.right_hover == row {
        c.out.events.push(E::SetMenuMode(mode));
    }
    out
}

/// `float num2 = 60f` (126 in the narrow cultures): the bars' left shift.
pub fn bar_shift(f: &Frame) -> f32 {
    if f.wide {
        126.0
    } else {
        60.0
    }
}

/// Category 3, lines 1092-1220 (`num22` 0 to 3): the "Mouse colour" label, the H, S and L bars and the write of `mouseColor`.
/// Leaves `Pass::row` at 4 and `anchor_r.x` reduced by `num23` (cut 4 starts with `vector6.X += num23`).
fn category3_colour(c: &mut Ctx, p: &mut Pass) {
    let num23 = p.f.num as f32;
    let num2 = bar_shift(&p.f);
    let slider = c.inp.mouse_color_slider;
    let mut hsl = slider.hsl();
    let f = p.f.clone();
    c.out.events.push(E::SetLegacyBars { h: slider.hue, s: slider.saturation, l: slider.luminance, a: slider.alpha });
    let mut row = 0;
    let t = c.env.menu(64);
    f.label_row(c, &t, row);
    row += 1;
    p.f.anchor_r[0] -= num23;
    let f = p.f.clone();
    // hue (1106-1146)
    if let Some(x) = hsl_bar(c, &f, row, num2, hsl[0], &lerp_hsl_h, 25) {
        hsl[0] = x;
    }
    special_feature(c, row, 5);
    row += 1;
    // saturation (1147-1184)
    let v3 = hsl;
    if let Some(x) = hsl_bar(c, &f, row, num2, hsl[1], &move |pc| lerp_hsl_s(v3, pc), 25) {
        hsl[1] = x;
    }
    special_feature(c, row, 6);
    row += 1;
    // luminance (1185-1219): the bar's value is remapped from 0.15..1 and written back as `x * 0.85 + 0.15`
    let mut v3 = hsl;
    v3[2] = ((v3[2] - 0.15) / (1.0 - 0.15)).clamp(0.0, 1.0);
    let v3c = v3;
    if let Some(x) = hsl_bar(c, &f, row, num2, v3[2], &move |pc| lerp_hsl_l(v3c, pc), 25) {
        hsl[2] = x * 0.85 + 0.15;
    }
    special_feature(c, row, 7);
    row += 1;
    if hsl[2] < 0.15 {
        hsl[2] = 0.15;
    }
    set_slider_and_colour(c, false, hsl, None);
    p.row = row;
}

/// `mouseColorSlider.SetHSL(hsl)` and `Main.mouseColor = mouseColorSlider.GetColor()` (or the border pair). Vanilla writes every
/// frame; the events are written when the value changes (an equal write is a no-op in vanilla, so the state is the same).
pub fn set_slider_and_colour(c: &mut Ctx, border: bool, hsl: [f32; 3], alpha: Option<f32>) {
    let cur: ColorSliders = if border { c.inp.mouse_border_color_slider } else { c.inp.mouse_color_slider };
    let new_alpha = alpha.unwrap_or(cur.alpha);
    if hsl != cur.hsl() || alpha.map_or(false, |a| a != cur.alpha) {
        c.out.events.push(E::SetColorSlider { border, hsl, alpha });
    }
    let color = ColorSliders::color(hsl, new_alpha);
    let old = ColorSliders::color(cur.hsl(), cur.alpha);
    if color != old {
        c.out.events.push(E::SetOption(if border { MenuOption::MouseBorderColour(color) } else { MenuOption::MouseColour(color) }));
    }
}
