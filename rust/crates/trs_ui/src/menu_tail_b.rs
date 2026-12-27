//! The shared tail of `Main.DrawMenu`, part 2 (plan 70, 8g1i2): `Main.cs` 52752-52973. It draws the item rows of the chain (the
//! five passes of each row's text: four black shadows and the row's own colour), runs the click pass (`focusMenu`,
//! `selectedMenu`, `selectedMenu2`), moves each row's scale towards 1 (focused) or 0.8, and records the character preview
//! (`flag4`). The gamepad lines (`MenuItemPositions`, `UILinkPointNavigator`) are not ported (decision 127).
//!
//! The click pass writes `selectedMenu` and `selectedMenu2` (client-kept). The mode code of the NEXT frame reads them, as
//! vanilla does: the chain of frame n+1 acts on the click of frame n. The actions the rows prepared are out events (the
//! chain's), never performed here.
//!
//! The sprite put for a frame's sprites ([`put_sprite`]) and the logo put ([`logo_put`]) map the records onto the UI batch.
//! The text puts ([`put_text`], [`put_border_text`]) go through the `textdraw` helpers (`draw_string`, `draw_border_string_four_way`).
//!
//! The footer ([`run_footer`], Main.cs 52974-53025, the kept parts) is the end of `DrawMenu`: the version line, the cursor and
//! mouse text hooks and the boot fade. The social links, the Workshop and issue reporter indicators, the IME panel and the
//! gamepad record are hidden or not ported (decisions 127 and 130); see the 8g1j status.

use trs_render::ui::{UiBatch, UiError};

use crate::draw::Assets;
use crate::link_points::LinkPointOut;
use crate::menu::{mode, BorderTextPut, FrameCtx, LogoDraw, MenuDraw, MenuEvent, MenuHook, Rgba, SpritePut, TextPut, MAX_MENU_ITEMS};
use crate::menu_tail_a::{menu_grey, BLACK};
use crate::textdraw::{self, FontId, TextFonts};

/// The black alpha of the version line: `(byte)((float)(int)A * 0.3f)` with A = 255 (Main.cs 53197).
const VERSION_ALPHA: u8 = (255.0f32 * 0.3f32) as u8;
/// The boot fade's texture (`TextureAssets.Fade` = `Images\fade-out`, `AssetInitializer.cs` 616).
pub const FADE_ASSET: &str = "Images/fade-out";

/// `Main.mcColor` (`new Color(1f, 0.6f, 0f)`), `hcColor` (1f, 0.15f, 0.1f), `highVersionColor` (255, 255, 0) and
/// `errorColor` (255, 0, 0). The float constructor truncates each channel (`x * 255`; decision 98).
pub const MC_COLOUR: Rgba = [255, 153, 0, 255];
pub const HC_COLOUR: Rgba = [255, 38, 25, 255];
pub const HIGH_VERSION_COLOUR: Rgba = [255, 255, 0, 255];
pub const ERROR_COLOUR: Rgba = [255, 0, 0, 255];
const FOCUS_SOUND: i32 = 12;

/// The lit colour of a row's pass 4: `(byte)((255 + c) / 2)` per channel, the alpha kept.
fn lit(c: Rgba) -> Rgba {
    [((255 + c[0] as i32) / 2) as u8, ((255 + c[1] as i32) / 2) as u8, ((255 + c[2] as i32) / 2) as u8, c[3]]
}

/// The colour of a row's text by its style (`array6`): 0 the menu grey, 1 MC, 2 HC, 3 high version, 4 to 6 error.
fn style_colour(style: u8, grey: Rgba) -> Rgba {
    match style {
        1 => MC_COLOUR,
        2 => HC_COLOUR,
        3 => HIGH_VERSION_COLOUR,
        4..=6 => ERROR_COLOUR,
        _ => grey,
    }
}

/// The shadow offset of pass `n` (0 to 4; pass 4 is the row's own colour at the origin).
fn pass_offset(n: usize) -> (i32, i32) {
    match n {
        0 => (-2, 0),
        1 => (2, 0),
        2 => (0, -2),
        3 => (0, 2),
        _ => (0, 0),
    }
}

/// `Main.cs` 52752-52973: the item rows, the click pass, the scales and the preview. `num49` is the focus at the start of the
/// shared tail (52168), before its reset.
pub(crate) fn run_tail_b(ctx: &mut FrameCtx, num49: i32) {
    let measure = ctx.measure;
    let m = ctx.input.tail.mouse;
    let grey_channel = menu_grey(ctx.input.tile_color_r);
    let grey: Rgba = [grey_channel, grey_channel, grey_channel, 255];
    let num2 = ctx.items.y_start;
    let num3 = ctx.items.center_x;
    let num4 = ctx.items.spacing;
    let count = (ctx.items.count.max(0) as usize).min(MAX_MENU_ITEMS);
    let mouse_text = ctx.input.tail.mouse_text_color as i32;
    let menu_mode = ctx.state.menu_mode;
    let net_mode = ctx.net_mode;
    let mut flag10 = false;

    for i in 0..count {
        let Some(text) = ctx.items.items[i].text.clone() else {
            continue;
        };
        let it = ctx.items.items[i].clone();
        // vector3: the half measure (`vector3.X *= 0.5f; vector3.Y *= 0.5f`).
        let measured = measure(&text);
        let half = [measured[0] * 0.5, measured[1] * 0.5];
        // `num2 + num4 * i` (the row's y); the hover adds `array4` (`y_offset`) and the draw adds it after the scale.
        let row = num2 + num4 * i as i32;
        let base_x = num3 as f32;

        for pass in 0..5usize {
            // Colour (Main.cs 52858-52918): pass 4 takes the style colour, lit; the other passes are black.
            let mut c = BLACK;
            if pass == 4 {
                c = lit(style_colour(it.style, grey));
            }
            let mut a103 = (255.0f32 * (ctx.state.tail.item_scale[i] * 2.0 - 1.0)) as i32;
            if it.active {
                a103 = 255;
            }
            let mut r = (c[0] as i32 - (255 - a103)).max(0);
            let mut g = (c[1] as i32 - (255 - a103)).max(0);
            let mut b = (c[2] as i32 - (255 - a103)).max(0);
            if pass == 4 && num49 == i as i32 {
                // The focused row's glow mixes toward (255, 215, 0) (`num49 == num101 && num102 == 4`).
                let k = a103 as f32 / 255.0;
                r = (r as f32 * (1.0 - k) + 255.0 * k) as i32;
                g = (g as f32 * (1.0 - k) + 215.0 * k) as i32;
                b = (b as f32 * (1.0 - k) + 0.0 * k) as i32;
            }
            let mut colour: Rgba = [r as u8, g as u8, b as u8, a103 as u8];
            if it.tail_flag {
                if pass == 4 {
                    let f = |v: u8| ((v as i32 * mouse_text) / 300) as u8;
                    colour = [f(colour[0]), f(colour[1]), f(colour[2]), f(colour[3])];
                } else {
                    colour[3] = colour[3].wrapping_sub((mouse_text / 5) as u8);
                }
            }
            let (ox, oy) = pass_offset(pass);
            let mut scale = ctx.state.tail.item_scale[i];
            if menu_mode == mode::CONNECTION_LOST && i == 0 {
                scale *= 0.35;
            } else if menu_mode == mode::CONNECT_STATUS && i == 0 {
                scale *= 0.75;
            } else if net_mode == 2 {
                scale *= 0.5;
            }
            scale *= it.scale;
            let pos = [
                (num3 + ox) as f32 + it.x_offset as f32,
                (row + oy) as f32 + half[1] * it.scale + it.y_offset as f32,
            ];
            let origin = if it.no_hover { [0.0, half[1]] } else { half };
            ctx.draws.push(MenuDraw::Text(TextPut { font: FontId::DeathText, text: text.clone(), pos, color: colour, origin, scale }));
        }

        // `if (!array[num101] && !array2[num101]) MenuItemPositions.Add(...)` (Main.cs 52877-52880): the rows that are not
        // buttons add their position (plan 71, 9c6c; the list decides point 2000 below).
        if !it.active && !it.secondary {
            ctx.menu_item_positions.push([(num3 + it.x_offset) as f32, row as f32 + half[1] * it.scale + it.y_offset as f32]);
        }

        if !it.no_hover {
            // The centred rows (array8 false, Main.cs 52930-52969).
            ctx.items.items[i].wide = false;
            let v4 = [measured[0] * it.scale, measured[1] * it.scale];
            let x_left = base_x - v4[0] * 0.5 + it.x_offset as f32;
            let x_right = base_x + v4[0] * 0.5 * it.scale + it.x_offset as f32;
            let y0 = row + it.y_offset;
            let outside = !((m.x as f32) > x_left) || !((m.x as f32) < x_right) || m.y <= y0 || !((m.y as f32) < y0 as f32 + 50.0 * it.scale);
            if outside {
                continue;
            }
            click_pass_hit(ctx, i, &it, num49, &m, &mut flag10);
        } else {
            // The left-aligned rows (array8 true, Main.cs 52970-52998 of the hover, 52909-52926 of the draw).
            let v5 = [measured[0] * it.scale, measured[1] * it.scale];
            let y0 = row + it.y_offset;
            let outside = m.x <= num3 + it.x_offset || !((m.x as f32) < base_x + v5[0] + it.x_offset as f32) || m.y <= y0 || !((m.y as f32) < y0 as f32 + 50.0 * it.scale);
            if outside {
                continue;
            }
            click_pass_hit(ctx, i, &it, num49, &m, &mut flag10);
        }
    }

    if flag10 && num49 != ctx.state.focus_menu {
        ctx.events.push(MenuEvent::PlaySound(FOCUS_SOUND));
    }

    // `if (GamepadMainMenuHandler.MenuItemPositions.Count == 0)` (Main.cs 52938-52941): point 2000 orbits the screen centre
    // while the menu has no gamepad rows. `GlobalTimeWrappedHourly * (PI * 2)`, then `* 2` for the sine (C# float order).
    if ctx.menu_item_positions.is_empty() {
        let a = ctx.input.tail.global_time_hourly * (std::f32::consts::PI * 2.0);
        let cos = (a as f64).cos() as f32;
        let sin = ((a * 2.0) as f64).sin() as f32;
        let (sw, sh) = (ctx.input.screen_width as f32, ctx.input.screen_height as f32);
        let position = [sw / 2.0 + cos * 30.0, sh / 2.0 + (sin * 15.0 + 20.0)];
        ctx.link_points.push(LinkPointOut { id: 2000, position });
    }

    // The scale of each row moves towards 1 when focused and back to 0.8 otherwise (`maxMenuItems` rows, Main.cs 52999-53011).
    let focus = ctx.state.focus_menu;
    for n in 0..MAX_MENU_ITEMS {
        let s = &mut ctx.state.tail.item_scale[n];
        if n as i32 == focus {
            if *s < 1.0 {
                *s += 0.02;
            }
            if *s > 1.0 {
                *s = 1.0;
            }
        } else if (*s as f64) > 0.8 {
            *s -= 0.02;
        }
    }

    // The character preview (`flag4`, Main.cs 52961-52972): the pending player at `num7 + screenPosition`.
    if ctx.layout.show_character_preview {
        let sp = ctx.state.screen_position;
        let pos = [ctx.layout.aux_x as f32 + sp[0], ctx.layout.aux_y as f32 + sp[1]];
        ctx.draws.push(MenuDraw::PendingPlayerPreview { pos });
    }
}

/// The hit of a row (the part after the box test): `focusMenu = i`, then the disabled rows lose it, the focus change sounds,
/// and the clicks set the selection.
fn click_pass_hit(ctx: &mut FrameCtx, i: usize, it: &crate::menu::MenuItem, num49: i32, m: &crate::menu_tail_a::TailMouse, flag10: &mut bool) {
    ctx.state.focus_menu = i as i32;
    if it.active || it.secondary {
        ctx.state.focus_menu = -1;
        return;
    }
    if num49 != ctx.state.focus_menu {
        *flag10 = true;
    }
    if m.left_release && m.left {
        ctx.state.selected_menu = i as i32;
    }
    if m.right_release && m.right {
        ctx.state.selected_menu2 = i as i32;
    }
}

/// The logo's put (`spriteBatch.Draw` of `TextureAssets.Logo..`): the record's own fields, with the source of the texture.
pub fn logo_put(d: &LogoDraw) -> SpritePut {
    SpritePut {
        asset: d.asset,
        pos: d.position,
        dest_size: None,
        source: Some([d.source[0] as i32, d.source[1] as i32, d.source[2] as i32, d.source[3] as i32]),
        color: d.color,
        rotation: d.rotation,
        origin: d.origin,
        scale: d.scale,
    }
}

/// The footer of `DrawMenu` (Main.cs 52974-53025, the kept parts): `DrawVersionNumber` (Main.cs 53178-53215), the cursor and
/// mouse text hooks (52988-52989) and the boot fade (52990-53003). Hidden or not ported here: the social links (52974-52978,
/// 53167-53177), the Workshop and issue reporter draws (52986-52987), the IME panel (53005), the release flags (53006-53021,
/// the host's input), the gamepad record (53022-53024) and the `action` delegate (53025). `version_text` and `version_size`
/// are the host's `versionNumber` and its MouseText measure.
pub(crate) fn run_footer(ctx: &mut FrameCtx) {
    let b = menu_grey(ctx.input.tile_color_r);
    let screen_height = ctx.input.screen_height as f32;
    // `num113` (Main.cs 52973-52978): the social row (not drawn, decision 130) still adds its 32 px bump in mode 0 when not
    // drunk, so the version line sits 32 px up as in vanilla (user decision 2026-12-16).
    let up_bump = if !ctx.input.drunk_world_gen && ctx.state.menu_mode == 0 { 32.0f32 } else { 0.0f32 };

    if !ctx.input.drunk_world_gen {
        let text = ctx.input.version_text.clone();
        // `vector` is the half measure (`vector.X *= 0.5f; vector.Y *= 0.5f`).
        let vector = [ctx.input.version_size[0] * 0.5, ctx.input.version_size[1] * 0.5];
        // The lit colour of pass 4: R = (255 + R) / 2, then G and B = (255 + the new R) / 2 (the C# reads the new R).
        let r = ((255 + b as i32) / 2) as u8;
        let gb = ((255 + r as i32) / 2) as u8;
        for i in 0..5usize {
            let colour: Rgba = if i == 4 { [r, gb, gb, VERSION_ALPHA] } else { [0, 0, 0, VERSION_ALPHA] };
            let (num, num2) = match i {
                0 => (-2.0f32, 0.0f32),
                1 => (2.0, 0.0),
                2 => (0.0, -2.0),
                3 => (0.0, 2.0),
                _ => (0.0, 0.0),
            };
            let pos = [vector[0] + num + 10.0, screen_height - vector[1] + num2 - 2.0 - up_bump];
            ctx.draws.push(MenuDraw::Text(TextPut { font: FontId::MouseText, text: text.clone(), pos, color: colour, origin: vector, scale: 1.0 }));
        }
    }

    // `DrawCursor(DrawThickCursor())` and `DrawPendingMouseText()` (Main.cs 52988-52989): caller hooks.
    ctx.draws.push(MenuDraw::Hook(MenuHook::Cursor));
    ctx.draws.push(MenuDraw::Hook(MenuHook::PendingMouseText));

    // The boot fade (Main.cs 52990-53003): the counter goes down by one, then the sprite covers the screen at `(-5, -5)`
    // with the size plus 10, in the grey `(byte)num114` on all four channels.
    if ctx.state.fade_counter > 0 {
        ctx.state.fade_counter -= 1;
        let div = if ctx.state.quick_splash { 75.0f32 } else { 120.0f32 };
        let num114 = ctx.state.fade_counter as f32 / div * 255.0f32;
        let b2 = num114 as u8;
        ctx.draws.push(MenuDraw::Sprite(SpritePut {
            asset: FADE_ASSET,
            pos: [-5.0, -5.0],
            dest_size: Some([ctx.input.screen_width + 10, ctx.input.screen_height + 10]),
            source: None,
            color: [b2, b2, b2, b2],
            rotation: 0.0,
            origin: [0.0, 0.0],
            scale: 1.0,
        }));
    }
}

/// Puts one text record (`DrawString`: the DeathText rows, the MouseText version line) on the UI batch through
/// `textdraw::draw_string`. The record's single scale is the vector `(scale, scale)`, as vanilla's float overload.
pub fn put_text(batch: &mut UiBatch, fonts: &TextFonts, t: &TextPut) -> Result<(), UiError> {
    let text: Vec<u16> = t.text.encode_utf16().collect();
    textdraw::draw_string(batch, fonts, t.font, &text, t.pos, t.color, t.origin, [t.scale, t.scale])
}

/// Puts one border text record (`Utils.DrawBorderStringFourWay`) through `textdraw::draw_border_string_four_way`.
pub fn put_border_text(batch: &mut UiBatch, fonts: &TextFonts, t: &BorderTextPut) -> Result<(), UiError> {
    let text: Vec<u16> = t.text.encode_utf16().collect();
    textdraw::draw_border_string_four_way(batch, fonts, t.font, &text, t.pos[0], t.pos[1], t.text_color, t.border_color, t.origin, t.scale)
}

/// Puts one sprite record on the UI batch. A destination size stretches the texture to a rectangle at `pos`.
pub fn put_sprite(batch: &mut UiBatch, assets: &Assets, s: &SpritePut) -> Result<(), UiError> {
    let t = assets.get(s.asset);
    match s.dest_size {
        Some([w, h]) => batch.draw_rect(t.id, t.size, s.source, [s.pos[0] as i32, s.pos[1] as i32, w, h], s.color),
        None => batch.draw_at(t.id, t.size, s.source, s.pos, s.color, s.rotation, s.origin, [s.scale, s.scale], 0, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use crate::menu::tests::{input, TestRng};
    use crate::menu::{menu_frame, mode, MenuDraw, MenuEvent, MenuFrame, MenuHook, MenuInput, MenuItems, MenuState, SpritePut};
    use crate::menu_tail_a::TailMouse;
    use super::FADE_ASSET;

    /// One frame with the given mouse (no other input changes).
    fn frame(state: &mut MenuState, base: &MenuInput, mouse: TailMouse) -> MenuFrame {
        let mut i = base.clone();
        i.tail.mouse = mouse;
        menu_frame(state, &i, &mut TestRng::default())
    }

    /// The point inside row `row` of the frame's item arrays (the row's box starts at `y_start + spacing * row`).
    fn row_point(items: &MenuItems, row: usize) -> (i32, i32) {
        (items.center_x, items.y_start + items.spacing * row as i32 + items.items[row].y_offset + 10)
    }

    fn hover(state: &mut MenuState, base: &MenuInput, items: &MenuItems, row: usize) -> MenuFrame {
        let (x, y) = row_point(items, row);
        frame(state, base, TailMouse { x, y, ..TailMouse::default() })
    }

    fn click(state: &mut MenuState, base: &MenuInput, items: &MenuItems, row: usize) -> MenuFrame {
        let (x, y) = row_point(items, row);
        frame(state, base, TailMouse { x, y, left: true, left_release: true, ..TailMouse::default() })
    }

    /// Each row's hover sets the focus (and the focus sound), and its click sets the selection; the next frame's chain
    /// routes it. Mode 0 (the main menu): rows 0 to 6; row 3 is the hidden Workshop or resource packs row (no text, never hit).
    #[test]
    fn main_menu_hover_and_click_on_each_row() {
        let base = input();
        let expected = [
            Some(mode::CHARACTER_SELECT),
            Some(mode::MULTIPLAYER_HUB),
            Some(mode::MENU_UI_STATE),
            Some(mode::SETTINGS),
            Some(mode::SETTINGS),
            Some(mode::CREDITS),
            None,
        ];
        for row in [0usize, 1, 2, 4, 5, 6] {
            let mut state = MenuState { menu_mode: mode::MAIN, ..MenuState::default() };
            let learn = frame(&mut state, &base, TailMouse::default());
            assert_eq!(learn.items.count, 7);

            let h = hover(&mut state, &base, &learn.items, row);
            assert_eq!(state.focus_menu, row as i32, "row {row} hover");
            assert!(h.events.contains(&MenuEvent::PlaySound(12)), "row {row} focus sound");
            assert_eq!(state.selected_menu, -1);

            let c = click(&mut state, &base, &learn.items, row);
            assert_eq!(state.selected_menu, row as i32, "row {row} click pass");
            assert_eq!(c.mode_after_chain, mode::MAIN, "the click alone does not route");

            let r = frame(&mut state, &base, TailMouse::default());
            match expected[row] {
                Some(m) => {
                    assert!(r.events.contains(&MenuEvent::SetMenuMode(m)), "row {row} routes to {m}");
                    assert_eq!(r.mode_after_chain, m);
                }
                None => assert!(r.events.contains(&MenuEvent::QuitGame), "row {row} exits"),
            }
            assert_eq!(state.selected_menu, -1, "the tail clears the selection each frame");
        }
    }

    /// Mode 12 (the multiplayer hub): a row is hovered and clicked, and the Back row (row 2) returns to the main menu.
    #[test]
    fn hub_mode_12_row_hover_and_click() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MULTIPLAYER_HUB, ..MenuState::default() };
        let learn = frame(&mut state, &base, TailMouse::default());
        assert_eq!(learn.items.count, 3);
        hover(&mut state, &base, &learn.items, 2);
        assert_eq!(state.focus_menu, 2);
        click(&mut state, &base, &learn.items, 2);
        assert_eq!(state.selected_menu, 2);
        let r = frame(&mut state, &base, TailMouse::default());
        assert!(r.events.contains(&MenuEvent::SetMenuMode(mode::MAIN)));
        assert_eq!(r.mode_after_chain, mode::MAIN);
    }

    /// Mode 26 (the sound page): the music bar is dragged across two frames. The press sets the lock (no write yet); the
    /// held mouse writes the volume (the value is the position on the bar, 868 on the bar from 784 to 952 is one half).
    #[test]
    fn settings_volume_slider_drag_writes_the_music_volume() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::SETTINGS_EFFECTS - 2008 + 26, ..MenuState::default() };
        let mouse = TailMouse { x: 868, y: 332, left: true, ..TailMouse::default() };
        let press = frame(&mut state, &base, mouse);
        assert!(press.layout.flag2);
        assert_eq!(state.tail.right_lock, 3);
        assert!(!press.events.iter().any(|e| matches!(e, MenuEvent::SetMusicVolume(_))));

        let held = frame(&mut state, &base, mouse);
        let v = held.events.iter().find_map(|e| match e {
            MenuEvent::SetMusicVolume(v) => Some(*v),
            _ => None,
        });
        assert_eq!(v, Some(0.5));
        // The label is the volume before the drag (50%), and the bar is drawn at the handle.
        assert!(held.draws.iter().any(|d| matches!(d, MenuDraw::BorderText(t) if t.text == "50%")));
    }

    /// The scripted routing: six transitions in one run. Each step clicks a row, then the next frame routes it. The rows of a
    /// transition frame belong to the old mode (the chain of the new mode has not run), so each step reads the item
    /// positions from a stable frame of the mode it clicks in.
    #[test]
    fn scripted_routing_across_six_transitions() {
        let base = input();
        let mut state = MenuState::default();
        let stable = |state: &mut MenuState| frame(state, &base, TailMouse::default());

        // 1. Start (-1) goes to the main menu (0).
        let f = stable(&mut state);
        assert_eq!(f.previous_mode, mode::START);
        assert_eq!(f.mode_after_chain, mode::MAIN);

        // 2. Main menu row 1 (Multiplayer) to the hub (12).
        let items = stable(&mut state).items;
        click(&mut state, &base, &items, 1);
        let r = stable(&mut state);
        assert!(r.events.contains(&MenuEvent::SetMenuMode(mode::MULTIPLAYER_HUB)));
        assert_eq!(r.mode_after_chain, mode::MULTIPLAYER_HUB);

        // 3. The hub's Back (row 2) to the main menu (0).
        let items = stable(&mut state).items;
        click(&mut state, &base, &items, 2);
        let r = stable(&mut state);
        assert!(r.events.contains(&MenuEvent::SetMenuMode(mode::MAIN)));
        assert_eq!(r.mode_after_chain, mode::MAIN);

        // 4. Main menu row 5 (Credits; row 3 is the port's Mods) to 3000.
        let items = stable(&mut state).items;
        click(&mut state, &base, &items, 5);
        let r = stable(&mut state);
        assert!(r.events.contains(&MenuEvent::SetMenuMode(mode::CREDITS)));
        assert!(r.events.contains(&MenuEvent::ActivateCreditsRoll));
        assert_eq!(r.mode_after_chain, mode::CREDITS);

        // 5. Credits' Back (row 0) to the main menu (0).
        let items = stable(&mut state).items;
        click(&mut state, &base, &items, 0);
        let r = stable(&mut state);
        assert!(r.events.contains(&MenuEvent::SetMenuMode(mode::MAIN)));
        assert_eq!(r.mode_after_chain, mode::MAIN);

        // 6. Main menu row 4 (Settings) to 11.
        let items = stable(&mut state).items;
        click(&mut state, &base, &items, 4);
        let r = stable(&mut state);
        assert!(r.events.contains(&MenuEvent::SetMenuMode(mode::SETTINGS)));
        assert_eq!(r.mode_after_chain, mode::SETTINGS);
    }

    /// The main menu's seven rows (vanilla's six and Mods) draw five passes each (four shadows and the row's own colour): 35 text draws.
    #[test]
    fn main_menu_rows_draw_five_passes_each() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MAIN, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        // The DeathText rows only: the footer's five MouseText version passes come after them (see the footer test).
        let texts = f.draws.iter().filter(|d| matches!(d, MenuDraw::Text(t) if t.font == crate::textdraw::FontId::DeathText)).count();
        assert_eq!(texts, 35);
        // The shadows are black (the alpha follows the row's scale, not checked here).
        assert!(f.draws.iter().any(|d| matches!(d, MenuDraw::Text(t) if t.color[0] == 0 && t.color[1] == 0 && t.color[2] == 0)));
    }

    /// The colour picker of mode 25 draws the hue row (hue and slider: 2), the saturation and luminosity rows (a bar, 168
    /// blips and a slider: 170 each), and nothing extra when the mouse is away. Mode 252 adds the alpha row (170).
    #[test]
    fn colour_picker_draw_counts() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MOUSE_COLOUR, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        assert!(f.layout.show_colour_picker);
        let sprites = f.draws.iter().filter(|d| matches!(d, MenuDraw::Sprite(_))).count();
        assert_eq!(sprites, 2 + 170 + 170);

        let mut state = MenuState { menu_mode: mode::MOUSE_BORDER_COLOUR, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        let sprites = f.draws.iter().filter(|d| matches!(d, MenuDraw::Sprite(_))).count();
        assert_eq!(sprites, 2 + 170 + 170 + 170);
    }

    /// A drag on the hue bar (mode 25) sets the hue from the mouse: the middle of the 178 px bar at x 871 is 0.5.
    #[test]
    fn colour_picker_hue_drag_sets_the_hue() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MOUSE_COLOUR, ..MenuState::default() };
        let mouse = TailMouse { x: 960, y: 320, left: true, ..TailMouse::default() };
        frame(&mut state, &base, mouse);
        assert_eq!(state.tail.picker.grab, 1, "the press starts the hue drag");
        let f = frame(&mut state, &base, mouse);
        assert_eq!(state.tail.picker.focus, 1);
        assert!((state.tail.picker.h - 0.5).abs() < 1e-6);
        assert_eq!(state.sel_color, trs_present::npc_draw::hsl_to_rgb(0.5, state.tail.picker.s, state.tail.picker.l));
        assert!(f.events.iter().all(|e| !matches!(e, MenuEvent::SetMusicVolume(_))));
    }

    fn mouse_text_records(f: &MenuFrame) -> Vec<&crate::menu::TextPut> {
        f.draws
            .iter()
            .filter_map(|d| match d {
                MenuDraw::Text(t) if t.font == crate::textdraw::FontId::MouseText => Some(t),
                _ => None,
            })
            .collect()
    }

    /// The whole frame of mode 0 ends with the footer: the version line in five passes (four black shadows and the lit
    /// grey), then the cursor and mouse text hooks. With `tile_color_r` 100 the grey is 151, so the lit colour is
    /// (203, 229, 229) and every shadow has alpha 76 (the 0.3 of 255).
    #[test]
    fn main_menu_frame_ends_with_the_version_line_and_the_hooks() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MAIN, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        let version = mouse_text_records(&f);
        assert_eq!(version.len(), 5);
        assert!(version.iter().all(|t| t.text == "v1.4.5.8" && t.scale == 1.0 && t.origin == [36.0, 7.0]));
        assert_eq!(version[4].color, [203, 229, 229, 76]);
        assert!(version[..4].iter().all(|t| t.color == [0, 0, 0, 76]));
        // The passes: left (-2), right (+2), up (-2), down (+2), then the lit text at the origin (vanilla 52990 of the C#).
        let pos: Vec<[f32; 2]> = version.iter().map(|t| t.pos).collect();
        assert_eq!(pos, vec![[44.0, 1039.0], [48.0, 1039.0], [46.0, 1037.0], [46.0, 1041.0], [46.0, 1039.0]]);
        // The last three draws are the five version passes' end, then the two hooks.
        let n = f.draws.len();
        assert_eq!(f.draws[n - 2], MenuDraw::Hook(MenuHook::Cursor));
        assert_eq!(f.draws[n - 1], MenuDraw::Hook(MenuHook::PendingMouseText));
        assert!(matches!(f.draws[n - 3], MenuDraw::Text(_)));
        // (The 32 px bump of the undrawn social row is applied in mode 0.) The social and Workshop draws are not in the frame (decision 130): no record names them.
        assert!(!f.draws.iter().any(|d| matches!(d, MenuDraw::Text(t) if t.text.contains("Workshop") || t.text.contains("Social"))));
    }

    /// Outside mode 0 the social row does not exist in vanilla (`menuMode == 0`), so the bump is 0 and the line sits at the bottom.
    #[test]
    fn version_line_bump_is_only_in_mode_0() {
        let base = input();
        let mut state = MenuState { menu_mode: 1, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        let v: Vec<[f32; 2]> = mouse_text_records(&f).iter().filter(|t| t.text == "v1.4.5.8").map(|t| t.pos).collect();
        assert_eq!(v.len(), 5);
        assert_eq!(v[4], [46.0, 1071.0]);
    }

    /// A drunk world skips the version line (`!WorldGen.drunkWorldGen`); the hooks stay.
    #[test]
    fn drunk_world_has_no_version_line() {
        let base = MenuInput { drunk_world_gen: true, ..input() };
        let mut state = MenuState { menu_mode: mode::MAIN, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        assert!(mouse_text_records(&f).is_empty());
        assert!(f.draws.iter().any(|d| *d == MenuDraw::Hook(MenuHook::Cursor)));
    }

    /// The boot fade: the counter goes down before the sprite is made, the grey is `(byte)(count / 120 * 255)` on all four
    /// channels, the sprite covers `(-5, -5)` with the screen plus 10. The quick splash divides by 75. At 0 nothing is drawn.
    #[test]
    fn boot_fade_counts_down_and_covers_the_screen() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MAIN, fade_counter: 120, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        assert_eq!(state.fade_counter, 119);
        let fade: Vec<&SpritePut> = f.draws.iter().filter_map(|d| match d { MenuDraw::Sprite(s) if s.asset == FADE_ASSET => Some(s), _ => None }).collect();
        assert_eq!(fade.len(), 1);
        assert_eq!(fade[0].pos, [-5.0, -5.0]);
        assert_eq!(fade[0].dest_size, Some([1930, 1090]));
        assert_eq!(fade[0].color, [252, 252, 252, 252]);

        let mut state = MenuState { menu_mode: mode::MAIN, fade_counter: 75, quick_splash: true, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        let fade = f.draws.iter().find_map(|d| match d { MenuDraw::Sprite(s) if s.asset == FADE_ASSET => Some(s.color), _ => None });
        assert_eq!(fade, Some([251, 251, 251, 251]));

        let mut state = MenuState { menu_mode: mode::MAIN, fade_counter: 0, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        assert!(!f.draws.iter().any(|d| matches!(d, MenuDraw::Sprite(s) if s.asset == FADE_ASSET)));
    }
}

/// Plan 71, 9c6c: the gamepad lines of the menu tail (`MenuItemPositions`, point 2000, the `Shortcuts` writes). Hand values at
/// 1920 x 1080 with the recorded textures (ColorBar 178 x 16): the picker's bar centres are `(num53 + 89, row + 8)` with
/// `num53 = 960 - 89 = 871` and `row = 320` (aux_y2 of the colour page, Main.cs 52213), so 328, 354, 380 and 406 (alpha).
/// The value bars sit at `valuePosition - (89, 0)`: x 957 - 89 = 868, y 332, 362, 392 (`num82 - 18 + 30/60/90`, num82 320);
/// the background bar at (920 - 89, 412) (`num91 + 12`, num91 400). UI scales 1.0, 1.5 and 2.0 multiply every stored value.
#[cfg(test)]
mod point_tests {
    use crate::link_points::{LinkPointOut, ShortcutsOut};
    use crate::menu::tests::{input, TestRng};
    use crate::menu::{menu_frame, mode, MenuFrame, MenuInput, MenuState};
    use crate::menu_tail_a::TailMouse;

    fn frame(state: &mut MenuState, base: &MenuInput, mouse: TailMouse) -> MenuFrame {
        let mut i = base.clone();
        i.tail.mouse = mouse;
        menu_frame(state, &i, &mut TestRng::default())
    }

    fn stored(p: &[f32; 2], scale: f32) -> [f32; 2] {
        [p[0] * scale, p[1] * scale]
    }

    /// Main.cs 52244-52373: the colour page (mode 25) adds three bar centres (hue, saturation, luminosity) before its rows;
    /// the mode 252 page adds the alpha centre (406). Each is checked at UI scales 1.0, 1.5 and 2.0.
    #[test]
    fn colour_page_bar_centres_at_three_ui_scales() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MOUSE_COLOUR, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        let want = [[960.0f32, 328.0], [960.0, 354.0], [960.0, 380.0]];
        assert_eq!(&f.menu_item_positions[..3], &want);
        for scale in [1.0f32, 1.5, 2.0] {
            for (got, w) in f.menu_item_positions[..3].iter().zip(want.iter()) {
                let s = stored(got, scale);
                assert!((s[0] - w[0] * scale).abs() < 1e-3 && (s[1] - w[1] * scale).abs() < 1e-3, "scale {scale}: {s:?}");
            }
        }
        assert!(f.link_points.is_empty(), "the picker's bars are in the list, so point 2000 is not set");

        let mut state = MenuState { menu_mode: mode::MOUSE_BORDER_COLOUR, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        assert_eq!(f.menu_item_positions[3], [960.0, 406.0]);
    }

    /// Hover on the hue bar (no press) writes `OPTIONS_BUTTON_SPECIALFEATURE = 5` (Main.cs 52244); the luminosity hover is 7.
    #[test]
    fn colour_page_hover_writes_the_special_feature() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MOUSE_COLOUR, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse { x: 900, y: 328, ..TailMouse::default() });
        assert!(f.shortcuts.contains(&ShortcutsOut::OptionsButtonSpecialFeature(5)));
        assert!(!f.shortcuts.contains(&ShortcutsOut::OptionsButtonSpecialFeature(7)));
        let mut state = MenuState { menu_mode: mode::MOUSE_COLOUR, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse { x: 900, y: 380, ..TailMouse::default() });
        assert!(f.shortcuts.contains(&ShortcutsOut::OptionsButtonSpecialFeature(7)));
    }

    /// Main.cs 52635-52663: the three volume bars (music 868, 332; sound 868, 362; ambient 868, 392) are the first entries of
    /// the list (the slider rows come before the item rows). Hovering the music bar writes feature 2 (Main.cs 52639).
    #[test]
    fn volume_bars_add_their_centres_and_write_the_feature() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::SETTINGS_EFFECTS - 2008 + 26, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse { x: 868, y: 332, ..TailMouse::default() });
        assert!(f.layout.flag2);
        assert_eq!(&f.menu_item_positions[..3], &[[868.0f32, 332.0], [868.0, 362.0], [868.0, 392.0]]);
        for scale in [1.0f32, 1.5, 2.0] {
            assert_eq!(stored(&f.menu_item_positions[1], scale), [868.0 * scale, 362.0 * scale]);
        }
        assert!(f.shortcuts.contains(&ShortcutsOut::OptionsButtonSpecialFeature(2)));
    }

    /// Main.cs 52735 and 52739: the background bar centre (831, 412) and feature 1 on its hover (mode 28).
    #[test]
    fn background_bar_adds_its_centre_and_writes_feature_1() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::SETTINGS_BACKGROUND_SCROLL, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse { x: 840, y: 412, ..TailMouse::default() });
        assert!(f.layout.flag3);
        assert!(f.menu_item_positions.contains(&[831.0, 412.0]));
        assert!(f.shortcuts.contains(&ShortcutsOut::OptionsButtonSpecialFeature(1)));
    }

    /// Main.cs 52938-52941: with no gamepad positions, point 2000 is at `(sw / 2 + cos * 30, sh / 2 + sin * 15 + 20)`, with
    /// `GlobalTimeWrappedHourly` 0.125: cos(pi / 4) = 0.70710678, sin(pi / 2) = 1, so (981.213, 575) at 1920 x 1080. The
    /// hand-off mode 888 has no rows and no picker. Stored values: 1.0 as the position, 1.5 and 2.0 times it.
    #[test]
    fn point_2000_orbits_when_the_list_is_empty() {
        let mut base = input();
        base.tail.global_time_hourly = 0.125;
        let mut state = MenuState { menu_mode: mode::MENU_UI_STATE, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        assert!(f.menu_item_positions.is_empty());
        assert_eq!(f.link_points.len(), 1);
        let p = f.link_points[0];
        assert_eq!(p.id, 2000);
        let want = [960.0f32 + 30.0 * 0.707_106_8, 540.0 + 15.0 + 20.0];
        assert!((p.position[0] - want[0]).abs() < 1e-2 && (p.position[1] - want[1]).abs() < 1e-3, "{:?}", p.position);
        for scale in [1.0f32, 1.5, 2.0] {
            let s = p.stored(scale);
            assert!((s[0] - want[0] * scale).abs() < 1e-2 && (s[1] - want[1] * scale).abs() < 1e-2, "scale {scale}: {s:?}");
        }
    }

    /// At time 0 the orbit is at its rightmost point: (960 + 30, 540 + 20) = (990, 560), stored as 990 and 1485, 840 at 1.5.
    #[test]
    fn point_2000_at_time_zero_is_the_hand_value() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MENU_UI_STATE, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        assert_eq!(f.link_points, vec![LinkPointOut { id: 2000, position: [990.0, 560.0] }]);
        assert_eq!(f.link_points[0].stored(1.5), [1485.0, 840.0]);
    }
}
