//! `IngameOptions.Draw` cut 1 (plan 70, 8g4a1; `IngameOptions.cs` 113-482): the panel frame, the category tabs (left side), the
//! right column's setup and category 0's first rows (the "Audio" label, the music and sound volume sliders). It returns the
//! [`Pass`] (the frame locals and the row counter) that cut 2 (`ingame_options_b.rs`) continues with.
//!
//! Gamepad lines (`UILinkPointNavigator.Shortcuts.*`: 197, 370, 448, 481) are not ported (decision 127).

use crate::ingame_options::{
    special_feature,
    draw_left_side, push_inv_bg, round_pct, Ctx, Frame, IngameOptionsEvent as E, OptionsDraw, Pass, WHITE,
};
use crate::link_points::{LinkPointOut, ShortcutsOut};
use crate::menu::MenuOption;

/// Runs `Draw` from its start to the end of the sound volume row (the mouse box after it). `Draw`'s row counter is left on the
/// sound row (`num14 == 2`); cut 2 starts with `num14++`.
pub fn draw_a1(c: &mut Ctx) -> Pass {
    c.st.can_consume_hover = true;
    c.st.skip_right_slot = [false; 20];
    let culture = c.inp.culture;
    let wide = culture.wide_text(); // flag
    let is_polish = culture.is_polish();
    let german = culture.is_german(); // isActive2
    let it_es = culture.italian_or_spanish(); // flag2
    let wrap = wide; // flag3
    let num = 70;
    let scale = 0.75f32;
    let mut num3 = 300.0f32;
    if is_polish {
        num3 = 200.0;
    }
    let click = c.inp.mouse_left && c.inp.mouse_left_release; // flag4
    let vector = [c.inp.screen[0] as f32, c.inp.screen[1] as f32];
    let size = [670.0f32, 480.0f32]; // vector2
    let origin = [vector[0] / 2.0 - size[0] / 2.0, vector[1] / 2.0 - size[1] / 2.0]; // vector3
    let num4 = 20;
    let n4 = num4 as f32;
    c.st.gui_hover = [
        crate::map_overlay::cs_int(origin[0] - n4),
        crate::map_overlay::cs_int(origin[1] - n4),
        crate::map_overlay::cs_int(size[0] + (num4 * 2) as f32),
        crate::map_overlay::cs_int(size[1] + (num4 * 2) as f32),
    ];
    push_inv_bg(c, origin[0] - n4, origin[1] - n4, size[0] + (num4 * 2) as f32, size[1] + (num4 * 2) as f32, Some(crate::draw::color_mul([33, 15, 91, 255], 0.685)));
    let box_rect = [origin[0] as i32 - num4, origin[1] as i32 - num4, size[0] as i32 + num4 * 2, size[1] as i32 + num4 * 2];
    if crate::ingame_options::rect_contains(box_rect, c.inp.mouse) {
        c.out.mouse_interface = true;
    }
    let title = c.env.text("GameUI.SettingsMenu");
    c.out.draws.push(OptionsDraw::BorderString { text: title, pos: [origin[0] + size[0] * 0.5, origin[1] + size[1] * 0.0], color: WHITE, scale: 1.0, anchor: [0.5, 0.0] });
    if wide {
        push_inv_bg(c, origin[0] + (num4 / 2) as f32, origin[1] + (num4 * 5 / 2) as f32, size[0] / 3.0 - n4, size[1] - (num4 * 3) as f32, None);
        push_inv_bg(c, origin[0] + size[0] / 3.0 + n4, origin[1] + (num4 * 5 / 2) as f32, size[0] * 2.0 / 3.0 - (num4 * 3 / 2) as f32, size[1] - (num4 * 3) as f32, None);
    } else {
        push_inv_bg(c, origin[0] + (num4 / 2) as f32, origin[1] + (num4 * 5 / 2) as f32, size[0] / 2.0 - n4, size[1] - (num4 * 3) as f32, None);
        push_inv_bg(c, origin[0] + size[0] / 2.0 + n4, origin[1] + (num4 * 5 / 2) as f32, size[0] / 2.0 - (num4 * 3 / 2) as f32, size[1] - (num4 * 3) as f32, None);
    }
    let mut num5 = 0.7f32;
    let mut num6 = 0.8f32;
    let mut num7 = 0.01f32;
    if wide {
        num5 = 0.4;
        num6 = 0.44;
    }
    if german {
        num5 = 0.55;
        num6 = 0.6;
    }
    if c.st.old_left_hover != c.st.left_hover && c.st.left_hover != -1 {
        c.out.events.push(E::PlaySound(12));
    }
    if c.st.old_right_hover != c.st.right_hover && c.st.right_hover != -1 {
        c.out.events.push(E::PlaySound(12));
    }
    if click && c.st.right_hover != -1 && !c.st.no_sound {
        c.out.events.push(E::PlaySound(12));
    }
    c.st.old_left_hover = c.st.left_hover;
    c.st.old_right_hover = c.st.right_hover;
    c.st.no_sound = false;
    let flag5 = c.inp.can_invite_social;
    let num8 = if flag5 { 1 } else { 0 };
    let num9 = 5 + num8 + 2 + 1 + i32::from(c.inp.mods);
    let mut vector4 = [origin[0] + size[0] / 4.0, origin[1] + (num4 * 5 / 2) as f32];
    let vector5 = [0.0f32 / (num9 + 1) as f32, (size[1] - (num4 * 5) as f32) / (num9 + 1) as f32];
    if wide {
        vector4[0] -= 55.0;
    }
    // IngameOptions.cs 197: Shortcuts.INGAMEOPTIONS_BUTTONS_LEFT = num9 + 1 (before the column loop).
    c.out.shortcuts.push(ShortcutsOut::IngameOptionsButtonsLeft(num9 + 1));
    for j in 0..=num9 {
        let flag6 = j >= 0 && j <= 3 && c.st.category == j;
        let ju = j as usize;
        if c.st.left_hover == j || flag6 {
            c.st.left_scale[ju] += num7;
        } else {
            c.st.left_scale[ju] -= num7;
        }
        if c.st.left_scale[ju] < num5 {
            c.st.left_scale[ju] = num5;
        }
        if c.st.left_scale[ju] > num6 {
            c.st.left_scale[ju] = num6;
        }
    }
    // IngameOptions.cs 1437-1443: SetPosition(2900 + n, vector4 + vector5 * (n + 1)) for n in 0..=num9. Emitted here (the
    // position does not change after the tab column) rather than after the rows; only the list order differs.
    for n in 0..=num9 {
        let k = (n + 1) as f32;
        c.out.link_points.push(LinkPointOut { id: 2900 + n, position: [vector4[0] + vector5[0] * k, vector4[1] + vector5[1] * k] });
    }
    c.st.left_hover = -1;
    let num10 = c.st.category;
    let mut num11 = 0;
    // tabs 0 to 3 select a category
    for (txt, cat) in [(c.env.menu(114), 0), (c.env.menu(210), 1), (c.env.menu(63), 2), (c.env.menu(218), 3)] {
        if draw_left_side(c, &txt, num11, vector4, vector5) {
            c.st.left_hover = num11;
            if click {
                c.st.category = cat;
                c.out.events.push(E::PlaySound(10));
            }
        }
        num11 += 1;
    }
    // controls
    let t = c.env.menu(66);
    if draw_left_side(c, &t, num11, vector4, vector5) {
        c.st.left_hover = num11;
        if click {
            c.st.close(c.inp, false, c.out);
            c.out.events.push(E::OpenKeybinds);
        }
    }
    num11 += 1;
    // Ours (user, 2026-12-30).
    if draw_left_side(c, "Quality of Life", num11, vector4, vector5) {
        c.st.left_hover = num11;
        if click {
            c.st.close(c.inp, false, c.out);
            c.out.events.push(E::OpenQuality);
        }
    }
    num11 += 1;
    if c.inp.mods {
        if draw_left_side(c, "Mod Settings", num11, vector4, vector5) {
            c.st.left_hover = num11;
            if click {
                c.st.close(c.inp, false, c.out);
                c.out.events.push(E::OpenModSettings);
            }
        }
        num11 += 1;
    }
    if flag5 {
        let t = c.env.menu(147);
        if draw_left_side(c, &t, num11, vector4, vector5) {
            c.st.left_hover = num11;
            if click {
                c.st.close(c.inp, false, c.out);
                c.out.events.push(E::OpenInviteInterface);
            }
        }
        num11 += 1;
    }
    let t = c.env.menu(131);
    if draw_left_side(c, &t, num11, vector4, vector5) {
        c.st.left_hover = num11;
        if click {
            c.st.close(c.inp, false, c.out);
            c.out.events.push(E::OpenAchievements);
        }
    }
    num11 += 1;
    let t = c.env.menu(118);
    if draw_left_side(c, &t, num11, vector4, vector5) {
        c.st.left_hover = num11;
        if click {
            c.st.close(c.inp, false, c.out);
        }
    }
    num11 += 1;
    let t = c.env.inter(35);
    if draw_left_side(c, &t, num11, vector4, vector5) {
        c.st.left_hover = num11;
        if click {
            c.st.close(c.inp, false, c.out);
            c.out.events.push(E::SaveAndQuit);
        }
    }
    let _ = num11;
    if num10 != c.st.category {
        c.st.right_scale = [0.0; 20];
    }
    let mut num13 = 0;
    match c.st.category {
        0 => {
            num13 = 17;
            num5 = 1.0;
            num6 = 1.001;
            num7 = 0.001;
        }
        1 | 2 => {
            // Category 2 has a row of ours (`category2`).
            num13 = if c.st.category == 2 { 15 } else { 14 };
            num5 = 1.0;
            num6 = 1.001;
            num7 = 0.001;
        }
        3 => {
            num13 = 15;
            num5 = 1.0;
            num6 = 1.001;
            num7 = 0.001;
        }
        _ => {}
    }
    if wide {
        num5 -= 0.1;
        num6 -= 0.1;
    }
    if german && c.st.category == 3 {
        num5 -= 0.15;
        num6 -= 0.15;
    }
    if it_es && (c.st.category == 0 || c.st.category == 3) {
        num5 -= 0.2;
        num6 -= 0.2;
    }
    // IngameOptions.cs 370: Shortcuts.INGAMEOPTIONS_BUTTONS_RIGHT = num13.
    c.out.shortcuts.push(ShortcutsOut::IngameOptionsButtonsRight(num13));
    let mut anchor_r = [origin[0] + size[0] * 3.0 / 4.0, origin[1] + (num4 * 5 / 2) as f32]; // vector6
    let mut off_r = [0.0f32 / (num13 + 1) as f32, (size[1] - (num4 * 3) as f32) / (num13 + 1) as f32]; // vector7
    if c.st.category == 2 {
        off_r[1] -= 2.0;
    }
    if wide {
        anchor_r[0] = origin[0] + size[0] * 2.0 / 3.0;
    }
    for l in 0..20usize {
        if c.st.right_lock == l as i32 || (c.st.right_hover == l as i32 && c.st.right_lock == -1) {
            c.st.right_scale[l] += num7;
        } else {
            c.st.right_scale[l] -= num7;
        }
        if c.st.right_scale[l] < num5 {
            c.st.right_scale[l] = num5;
        }
        if c.st.right_scale[l] > num6 {
            c.st.right_scale[l] = num6;
        }
    }
    c.st.in_bar = false;
    c.st.right_hover = -1;
    if !c.inp.mouse_left {
        c.st.right_lock = -1;
    }
    if c.st.right_lock == -1 {
        c.st.not_bar = false;
    }
    let f = Frame { wide, german, it_es, wrap, click, num, scale, num3, num4, num5, num6, num7, origin, size, anchor_r, off_r };
    let mut pass = Pass { f, row: 0, right_count: num13 };
    if c.st.category == 0 {
        category0_audio(c, &mut pass);
    }
    pass
}

/// Category 0, lines 413-482: the "Audio" label, music volume, sound volume.
fn category0_audio(c: &mut Ctx, p: &mut Pass) {
    let f = p.f.clone();
    let st_settings = c.inp.settings.clone();
    let mut row = 0;
    let t = c.env.menu(65);
    f.label_row(c, &t, row);
    row += 1;
    p.f.anchor_r[0] -= f.num as f32;
    let f = p.f.clone();
    // music volume
    let t = format!("{} {}%", c.env.menu(99), round_pct(st_settings.music_volume));
    let (v, dragging) = f.slider_row(c, &t, row, None, st_settings.music_volume, true);
    if dragging {
        c.out.events.push(E::SetOption(MenuOption::MusicVolume(v)));
    }
    f.slider_mouse_box(c, row);
    special_feature(c, row, 2);
    row += 1;
    // sound volume
    let t = format!("{} {}%", c.env.menu(98), round_pct(st_settings.sound_volume));
    let (v, dragging) = f.slider_row(c, &t, row, None, st_settings.sound_volume, false);
    if dragging {
        c.out.events.push(E::SetOption(MenuOption::SoundVolume(v)));
        c.st.no_sound = true;
    }
    f.slider_mouse_box(c, row);
    special_feature(c, row, 3);
    p.row = row;
}
