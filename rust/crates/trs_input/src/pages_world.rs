//! The gamepad link pages of the hair and clothes windows (plan 71, step 9, sub-step 9c5): page 11 hair styles
//! (`UILinksInitializer.cs` 1387-1428, cp13), page 12 hair colour (1429-1469, uILinkPage5), page 14 clothes styles
//! (1781-1809, uILinkPage6) and page 15 clothes colour (1810-1897, uILinkPage7).
//!
//! The colour pages move the sliders with the left thumbstick ([`crate::pages_containers::stick_step`]) and write the
//! local player's colours into [`crate::links_initializer::MainState`] (`PlayerColors`, `sel_color`, `voice_pitch_offset`).
//! The hue, saturation and luminance in `MainState` are the sliders' values; the colour is `hslToRgb` of them.
//!
//! Vanilla differences: none intended. `Main.rgbToHsl(Main.selColor)` (cs 1441, 1829) is a pure function whose result is
//! unused (the `Vector3.Clamp` next to it has no effect), so the port does not compute it.

use crate::links_initializer::{hsl_to_rgb, LinkHost, SOUND_SLIDER};
use crate::pages_containers::{command, mouse_left_point, page_line, point_text, stick_step};
use crate::pages_inventory::link_host;
use crate::ui_link::{LinkEnv, UILinkPage, UILinkPoint};

/// `Lang.misc[73]` "Select" on MouseLeft (cs 1392-1393): the hair style points' text.
fn hair_style_point_text(h: &mut LinkHost, _id: i32) -> String {
    command(h, "LegacyMisc.73", &["MouseLeft"])
}

/// `value` of the cloth points (cs 107, "Select" on MouseLeft).
fn cloth_point_text(h: &mut LinkHost, id: i32) -> String {
    mouse_left_point(h, id)
}

// ----- page 11 hair styles (cs 1387-1428, cp13) -----

/// `cp13` (page 11): 15 hair style points 2605-2619 (5 per row, 3 rows), each with the "Select" text.
pub fn hair_style_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    for n in 2605..2620 {
        let mut p = UILinkPoint::new(n, true, n, n, n, n);
        p.on_special_interacts(point_text(hair_style_point_text));
        page.link_map.add(n, p);
    }
    page.on_update(hair_style_update);
    page.on_reach_end(hair_style_reach_end);
    let valid = |_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.hair_window;
    page.on_can_enter(valid);
    page.on_is_valid(valid);
    page.page_on_left = 12;
    page.page_on_right = 12;
    page
}

/// `cp13.UpdateEvent` (cs 1395-1408): the 5 columns and 3 rows of the styles; the last style of the list (`count` from
/// `Main.Hairstyles.AvailableHairstyles`) has no right neighbour.
fn hair_style_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let count = link_host(env).facts.hair_styles_available;
    let per = 5;
    let total = per * 3;
    for i in 0..total {
        let id = 2605 + i;
        let p = &mut page.link_map[id];
        p.left = if i % per == 0 { -3 } else { id - 1 };
        p.right = if (i + 1) % per == 0 || i == count - 1 { -4 } else { id + 1 };
        p.down = if i < total - per { id + per } else { -2 };
        p.up = if i < per { -1 } else { id - per };
    }
}

/// `cp13.ReachEndEvent` (cs 1409-1423): the style list moves by a row of 5, with the sound. Other ends do nothing.
fn hair_style_reach_end(_page: &mut UILinkPage, env: &mut dyn LinkEnv, _current: i32, next: i32) {
    let h = link_host(env);
    match next {
        -1 => {
            h.main.hair_start -= 5;
            h.out.sounds.push(SOUND_SLIDER);
        }
        -2 => {
            h.main.hair_start += 5;
            h.out.sounds.push(SOUND_SLIDER);
        }
        _ => {}
    }
}

// ----- page 12 hair colour (cs 1429-1469, uILinkPage5) -----

/// `uILinkPage5` (page 12): the hue, saturation and luminance bars (2600-2602) and the two buttons (2603, 2604). The
/// left thumbstick moves the bar under the point; with a change the hair colour is written and the sound plays.
pub fn hair_colour_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    page.link_map.add(2600, UILinkPoint::new(2600, true, -3, -4, -1, 2601));
    page.link_map.add(2601, UILinkPoint::new(2601, true, -3, -4, 2600, 2602));
    page.link_map.add(2602, UILinkPoint::new(2602, true, -3, -4, 2601, 2603));
    page.link_map.add(2603, UILinkPoint::new(2603, true, -3, 2604, 2602, -2));
    page.link_map.add(2604, UILinkPoint::new(2604, true, 2603, -4, 2602, -2));
    page.on_update(hair_colour_update);
    let valid = |_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.hair_window;
    page.on_can_enter(valid);
    page.on_is_valid(valid);
    page.page_on_left = 11;
    page.page_on_right = 11;
    page
}

/// `uILinkPage5.UpdateEvent` (cs 1436-1466): the bar under the current point moves by the stick step (the luminance has
/// a floor of 0.15). A change writes the hair colour (`Main.selColor` and the player's hair) while the hair window is
/// open, and plays the sound.
fn hair_colour_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (x, current) = {
        let h = link_host(env);
        let x = stick_step(h.facts.thumbstick_left.0, h.facts.interface_deadzone_x);
        (x, page.current_point)
    };
    let h = link_host(env);
    if current == 2600 {
        h.main.h_bar = (h.main.h_bar + x).clamp(0.0, 1.0);
    }
    if current == 2601 {
        h.main.s_bar = (h.main.s_bar + x).clamp(0.0, 1.0);
    }
    if current == 2602 {
        h.main.l_bar = (h.main.l_bar + x).clamp(0.15, 1.0);
    }
    if x != 0.0 {
        if h.facts.hair_window {
            let colour = hsl_to_rgb(h.main.h_bar, h.main.s_bar, h.main.l_bar, 255);
            h.main.player_colors.hair = colour;
            h.main.sel_color = colour;
        }
        h.out.sounds.push(SOUND_SLIDER);
    }
}

// ----- page 14 clothes styles (cs 1781-1809, uILinkPage6) -----

/// `uILinkPage6` (page 14): the eight clothes points 2805-2813 (the Select text on six of them, cs 1790-1800).
/// The clothes window is the validity; enter releases the inventory, leave locks the tile interactions.
pub fn clothes_style_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    page.link_map.add(2806, UILinkPoint::new(2806, true, 2805, 2807, -1, 2808));
    page.link_map.add(2807, UILinkPoint::new(2807, true, 2806, 2810, -1, 2809));
    page.link_map.add(2808, UILinkPoint::new(2808, true, 2813, 2809, 2806, -2));
    page.link_map.add(2809, UILinkPoint::new(2809, true, 2808, 2811, 2807, -2));
    page.link_map.add(2810, UILinkPoint::new(2810, true, 2807, -4, -1, 2811));
    page.link_map.add(2811, UILinkPoint::new(2811, true, 2809, -4, 2810, -2));
    page.link_map.add(2805, UILinkPoint::new(2805, true, -3, 2806, -1, 2813));
    page.link_map.add(2813, UILinkPoint::new(2813, true, -3, 2808, 2805, -2));
    for id in [2806, 2807, 2808, 2809, 2805, 2813] {
        page.link_map[id].on_special_interacts(point_text(cloth_point_text));
    }
    let valid = |_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.clothes_window;
    page.on_can_enter(valid);
    page.on_is_valid(valid);
    page.on_enter(clothes_enter);
    page.on_leave(clothes_leave);
    page.page_on_left = 15;
    page.page_on_right = 15;
    page
}

/// `uILinkPage6.EnterEvent` (cs 1804-1808): the inventory is released (`releaseInventory = false`).
fn clothes_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    link_host(env).out.release_inventory_cleared = true;
}

/// `LeaveEvent` of pages 14 and 15 (cs 1803-1806, 1891-1894): `Player.LockGamepadTileInteractions()`.
fn clothes_leave(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    link_host(env).out.lock_tile_interactions += 1;
}

// ----- page 15 clothes colour (cs 1810-1897, uILinkPage7) -----

/// `uILinkPage7` (page 15): the hue, saturation and luminance (2800-2802), the voice pitch (2812) and the two buttons
/// (2803, 2804). The Select text on six of them (cs 1820-1826).
pub fn clothes_colour_page(_host: &LinkHost) -> UILinkPage {
    let mut page = UILinkPage::new();
    page.on_special_interacts(page_line);
    page.link_map.add(2800, UILinkPoint::new(2800, true, -3, -4, -1, 2801));
    page.link_map.add(2801, UILinkPoint::new(2801, true, -3, -4, 2800, 2802));
    page.link_map.add(2802, UILinkPoint::new(2802, true, -3, -4, 2801, 2812));
    page.link_map.add(2812, UILinkPoint::new(2812, true, -3, -4, 2802, 2803));
    page.link_map.add(2803, UILinkPoint::new(2803, true, -3, 2804, 2812, -2));
    page.link_map.add(2804, UILinkPoint::new(2804, true, 2803, -4, 2812, -2));
    for id in [2800, 2801, 2802, 2812, 2803, 2804] {
        page.link_map[id].on_special_interacts(point_text(cloth_point_text));
    }
    page.on_update(clothes_colour_update);
    let valid = |_page: &mut UILinkPage, env: &mut dyn LinkEnv| link_host(env).facts.clothes_window;
    page.on_can_enter(valid);
    page.on_is_valid(valid);
    page.on_enter(clothes_colour_enter);
    page.on_leave(clothes_leave);
    page.page_on_left = 14;
    page.page_on_right = 14;
    page
}

/// `uILinkPage7.UpdateEvent` (cs 1824-1885): the bar or the voice pitch under the current point moves by the stick step.
/// A change sets the selected colour and, with the clothes window open, the colour of the cloth `selClothes` picks (0 shirt,
/// 1 undershirt, 2 pants, 3 shoe); the sound plays except on the voice pitch. On the voice pitch the hurt sound plays when
/// the stick is released after a drag (`WasDraggingPlayerAudio`).
fn clothes_colour_update(page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let (x, current) = {
        let h = link_host(env);
        let x = stick_step(h.facts.thumbstick_left.0, h.facts.interface_deadzone_x);
        (x, page.current_point)
    };
    let h = link_host(env);
    if current == 2800 {
        h.main.h_bar = (h.main.h_bar + x).clamp(0.0, 1.0);
    }
    if current == 2801 {
        h.main.s_bar = (h.main.s_bar + x).clamp(0.0, 1.0);
    }
    if current == 2802 {
        h.main.l_bar = (h.main.l_bar + x).clamp(0.15, 1.0);
    }
    if current == 2812 {
        h.main.voice_pitch_offset = (h.main.voice_pitch_offset + x).clamp(-1.0, 1.0);
    }
    if x != 0.0 {
        if h.facts.clothes_window {
            let colour = hsl_to_rgb(h.main.h_bar, h.main.s_bar, h.main.l_bar, 255);
            h.main.sel_color = colour;
            let c = &mut h.main.player_colors;
            match h.main.sel_clothes {
                0 => c.shirt = colour,
                1 => c.under_shirt = colour,
                2 => c.pants = colour,
                3 => c.shoe = colour,
                _ => {}
            }
        }
        if current != 2812 {
            h.out.sounds.push(SOUND_SLIDER);
        }
    }
    if current == 2812 {
        let dragging = x != 0.0;
        if h.main.was_dragging_player_audio && !dragging {
            h.out.hurt_sounds += 1;
        }
        h.main.was_dragging_player_audio = dragging;
    }
}

/// `uILinkPage7.EnterEvent` (cs 1886-1890): the inventory is released and the drag flag cleared.
fn clothes_colour_enter(_page: &mut UILinkPage, env: &mut dyn LinkEnv) {
    let h = link_host(env);
    h.out.release_inventory_cleared = true;
    h.main.was_dragging_player_audio = false;
}
