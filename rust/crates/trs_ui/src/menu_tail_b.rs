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
//! The text puts are not mapped yet (the DeathText draw records are kept for the host; see the 8g1i status).

use trs_render::ui::{UiBatch, UiError};

use crate::draw::Assets;
use crate::menu::{mode, FrameCtx, LogoDraw, MenuDraw, MenuEvent, Rgba, SpritePut, TextPut, MAX_MENU_ITEMS};
use crate::menu_tail_a::{menu_grey, BLACK};
use crate::textdraw::FontId;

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
    use crate::menu::{menu_frame, mode, MenuDraw, MenuEvent, MenuFrame, MenuInput, MenuItems, MenuState};
    use crate::menu_tail_a::TailMouse;

    /// One frame with the given mouse (no other input changes).
    fn frame(state: &mut MenuState, base: &MenuInput, mouse: TailMouse) -> MenuFrame {
        let mut i = base.clone();
        i.tail.mouse = mouse;
        menu_frame(state, &i, &mut TestRng::default())
    }

    /// The point inside row `row` of the frame's item arrays (the row's box starts at `y_start + spacing * row`).
    fn row_point(items: &MenuItems, row: usize) -> (i32, i32) {
        (items.center_x, items.y_start + items.spacing * row as i32 + 10)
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
    /// routes it. Mode 0 (the main menu): rows 0 to 5.
    #[test]
    fn main_menu_hover_and_click_on_each_row() {
        let base = input();
        let expected = [
            Some(mode::CHARACTER_SELECT),
            Some(mode::MULTIPLAYER_HUB),
            Some(mode::MENU_UI_STATE),
            Some(mode::SETTINGS),
            Some(mode::CREDITS),
            None,
        ];
        for row in 0..6usize {
            let mut state = MenuState { menu_mode: mode::MAIN, ..MenuState::default() };
            let learn = frame(&mut state, &base, TailMouse::default());
            assert_eq!(learn.items.count, 6);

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

        // 4. Main menu row 4 (Credits) to 3000.
        let items = stable(&mut state).items;
        click(&mut state, &base, &items, 4);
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

        // 6. Main menu row 3 (Settings) to 11.
        let items = stable(&mut state).items;
        click(&mut state, &base, &items, 3);
        let r = stable(&mut state);
        assert!(r.events.contains(&MenuEvent::SetMenuMode(mode::SETTINGS)));
        assert_eq!(r.mode_after_chain, mode::SETTINGS);
    }

    /// The main menu's six rows draw five passes each (four shadows and the row's own colour): 30 text draws.
    #[test]
    fn main_menu_rows_draw_five_passes_each() {
        let base = input();
        let mut state = MenuState { menu_mode: mode::MAIN, ..MenuState::default() };
        let f = frame(&mut state, &base, TailMouse::default());
        let texts = f.draws.iter().filter(|d| matches!(d, MenuDraw::Text(_))).count();
        assert_eq!(texts, 30);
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
}
