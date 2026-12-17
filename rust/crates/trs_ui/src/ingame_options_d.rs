//! `IngameOptions.Draw` cut 4 (plan 70, 8g4a4; `IngameOptions.cs` 1221-1467): the second half of category 3 (the border colour's
//! label and its H, S, L and opacity bars, the lock-on and smart cursor rows) and the end of `Draw` (the hover lock and the calls
//! into the rest of the interface). Cut 3 leaves `Pass::row` at 4 and `anchor_r.x` reduced by `num23` in category 3.
//!
//! Gamepad lines are not ported (decision 127): the `UILinkPointNavigator.SetPosition` loops (1441-1455),
//! `INGAMEOPTIONS_BUTTONS_RIGHT`, `OPTIONS_BUTTON_SPECIALFEATURE`, the `UsingGamepad` bar sync (1237) and
//! `Main.DrawGamepadInstructions()`.

use crate::ingame_options::{
    special_feature, Ctx, IngameOptionsEvent as E, OptionsDraw, OptionsHook, Pass};
use crate::ingame_options_c::{bar_shift, hsl_bar, lerp_hsl_h, lerp_hsl_l, lerp_hsl_s, set_slider_and_colour};
use crate::menu::MenuOption;
use crate::menu_modes_g::LockOnMode;
use trs_present::npc_draw::hsl_to_rgb;

/// Continues `Draw` after cut 3 and ends it.
pub fn draw_a4(c: &mut Ctx, pass: &mut Pass) {
    if c.st.category == 3 {
        category3_rest(c, pass);
    }
    if c.st.right_hover != -1 && c.st.right_lock == -1 {
        c.st.right_lock = c.st.right_hover;
    }
    let h = |c: &mut Ctx, k| c.out.draws.push(OptionsDraw::Hook(k));
    h(c, OptionsHook::SettingsButton);
    h(c, OptionsHook::ClearMouseText);
    h(c, OptionsHook::GuiBarsDraw);
    h(c, OptionsHook::DrawMouseOver);
    h(c, OptionsHook::RestartBatchForCursor);
    h(c, OptionsHook::DrawCursor);
}

/// Category 3, lines 1221-1435 (`num22` 4 to 14).
fn category3_rest(c: &mut Ctx, p: &mut Pass) {
    let s = c.inp.smart_cursor.clone();
    let num23 = p.f.num as f32;
    let num2 = bar_shift(&p.f);
    let mut row = p.row;
    p.f.anchor_r[0] += num23;
    let f = p.f.clone();
    f.label_row(c, "", row);
    row += 1;
    let t = c.env.menu(217);
    f.label_row(c, &t, row);
    row += 1;
    p.f.anchor_r[0] -= num23;
    let f = p.f.clone();
    let slider = c.inp.mouse_border_color_slider;
    let mut hsl = slider.hsl();
    // hue, saturation, luminance (1249-1355): the border bars use the raw value for each
    if let Some(x) = hsl_bar(c, &f, row, num2, hsl[0], &lerp_hsl_h, 252) {
        hsl[0] = x;
    }
    special_feature(c, row, 5);
    row += 1;
    let v3 = hsl;
    if let Some(x) = hsl_bar(c, &f, row, num2, hsl[1], &move |pc| lerp_hsl_s(v3, pc), 252) {
        hsl[1] = x;
    }
    special_feature(c, row, 6);
    row += 1;
    let v3 = hsl;
    if let Some(x) = hsl_bar(c, &f, row, num2, hsl[2], &move |pc| lerp_hsl_l(v3, pc), 252) {
        hsl[2] = x;
    }
    special_feature(c, row, 7);
    row += 1;
    // opacity (1356-1378): `ColorLerp_HSL_O` blends white to the colour
    let v3 = hsl;
    let mut alpha = slider.alpha;
    let lerp_o = move |pc: f32| crate::chat::color_lerp([255, 255, 255, 255], hsl_to_rgb(v3[0], v3[1], v3[2]), pc);
    if let Some(x) = hsl_bar(c, &f, row, num2, alpha, &lerp_o, 252) {
        alpha = x;
    }
    special_feature(c, row, 8);
    row += 1;
    set_slider_and_colour(c, true, hsl, Some(alpha));
    p.f.anchor_r[0] += num23;
    let f = p.f.clone();
    f.label_row(c, "", row);
    row += 1;
    // lock-on, smart blocks, cursor mode, axe after pickaxe (1397-1435)
    let t = c.env.menu(match s.lock_on {
        LockOnMode::FocusTarget => 232,
        LockOnMode::TargetClosest => 233,
        LockOnMode::ThreeDS => 234,
    });
    if f.text_row(c, &t, row, Some(0.9)) {
        c.st.right_hover = row;
        if f.click {
            c.out.events.push(E::CycleLockOnMode);
        }
    }
    row += 1;
    let t = c.env.menu(if s.blocks_enabled { 215 } else { 216 });
    if f.text_row(c, &t, row, Some(0.9)) {
        c.st.right_hover = row;
        if f.click {
            c.out.events.push(E::SetOption(MenuOption::SmartBlocksEnabled(!s.blocks_enabled)));
        }
    }
    row += 1;
    let t = c.env.menu(if s.toggle_mode { 121 } else { 122 });
    if f.button_row(c, &t, row) {
        c.out.events.push(E::SetOption(MenuOption::SmartCursorToggleMode(!s.toggle_mode)));
    }
    row += 1;
    let t = c.env.menu(if s.axe_after_pickaxe { 214 } else { 213 });
    if f.text_row(c, &t, row, Some(0.9)) {
        c.st.right_hover = row;
        if f.click {
            c.out.events.push(E::SetOption(MenuOption::SmartAxeAfterPickaxe(!s.axe_after_pickaxe)));
        }
    }
    row += 1;
    p.row = row;
}
