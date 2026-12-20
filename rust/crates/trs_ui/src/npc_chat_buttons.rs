//! The NPC chat choice buttons (plan 70, 8e3c): `NPCChatPanel.DrawButtons` (GameContent/UI/NPCChatPanel.cs 88-162) and
//! `PrepareInteractions` (164-176) as the caller's list, with the hover rule, the click out event, and the sound 12 on a hover
//! change (`_lastHovered`).
//!
//! The button list is a caller input (decision 2): each choice carries its `kind` (echoed in the click out event), its label, the
//! exclamation flag (`ShowExclamation`), and its coin value and chat colour after `TryAddCoins` (the managed `NPCInteractions`
//! and the `GetCoinValueText_*` overrides, decision 2 and 8e3d). `Condition` and `Interact` stay on the managed side: a click is
//! reported as `ButtonsOut::interact` and never performed here.
//!
//! Client-kept UI state (not in the snapshot): `_lastHovered` (`ButtonsState::last_hovered`, -1 at start and at `Close`).
//! Out events: `interact` (the click's `Interact()`, which clears `Main.mouseLeftRelease`), `mouse_interface`, `release_use_item`,
//! and `sound` (sound 12). Gaps are listed in the status section (plan 70, "8e3c status").

use trs_render::ui::{Dst, UiBatch, UiError};

use crate::chat::{color_lerp, string_size_of_text, Rgba, BLACK, WHITE};
use crate::draw::Assets;
use crate::link_points::LinkPointOut;
use crate::npc_chat_panel::button_lines;
use crate::slot::{draw_item_coin, SlotDrawError};
use crate::textdraw::{draw_border_string_four_way, draw_colored_string, draw_colored_string_shadow, FontId, TextFonts};

/// `Color.Brown` (the hovered label's shadow colour, NPCChatPanel.cs 113).
pub const BROWN: Rgba = [165, 42, 42, 255];
/// `Images/UI/UI_quickicon1` (`Utils.DrawNotificationIcon`, Utils.cs 445).
pub const QUICK_ICON: &str = "Images/UI/UI_quickicon1";
/// `AllowedInteractionsPerLine` (4): the choices per row.
pub const PER_LINE: usize = 4;
/// The row height of a button (`22`).
pub const ROW_HEIGHT: i32 = 22;
/// The gap between two buttons of a row (`30`), and the width a button keeps for the coin row after its text (`106`).
pub const BUTTON_GAP: i32 = 30;
pub const COIN_BLOCK: i32 = 106;
/// The label's width cap before it is shrunk (`stringSize.X > 260f`).
pub const LABEL_CAP: f32 = 260.0;
/// The idle and hovered label scales (`num3 = 0.9f`, `1.2f`).
pub const SCALE_IDLE: f32 = 0.9;
pub const SCALE_HOVER: f32 = 1.2;
/// `SoundEngine.PlaySound(12)`: the hover change sound.
pub const HOVER_SOUND: u16 = 12;

/// One choice of the caller's list (`NPCInteractions.All` filtered by `Condition`, in order).
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// The caller's id for the `NPCInteraction` (echoed in `ButtonsOut::interact`).
    pub kind: i32,
    /// `GetText()`: the label, no tags.
    pub label: Vec<u16>,
    /// `ShowExclamation`: the notification icon after the label.
    pub show_exclamation: bool,
    /// `TryAddCoins`: the coin value. A value above 0 is the coin row (`flag`); 0 draws no coins.
    pub coin_value: i64,
    /// The chat colour after `TryAddCoins` (it may be overridden by the tax or nurse text, 8e3d). `None` is the default from
    /// `mouseTextColor`: `(b, (int)(b / 1.1), b / 2, b)`.
    pub chat_color: Option<Rgba>,
}

/// The caller's inputs of one draw of the buttons.
pub struct ButtonsIn<'a> {
    /// The panel rectangle `[x, y, w, h]` (8e3b `PanelOut::rect`): the buttons start from its bottom left.
    pub panel: [i32; 4],
    /// The choices, in order (their count sets the rows: `button_lines`).
    pub choices: &'a [Choice],
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [i32; 2],
    /// `Main.mouseTextColor`.
    pub mouse_text_color: u8,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `Main.mouseLeft` and `Main.mouseLeftRelease`.
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `PlayerInput.UsingGamepad` (the sound rule).
    pub using_gamepad: bool,
    /// `Main.GlobalTimeWrappedHourly` (the notification icon's pulse).
    pub time_hourly: f32,
    /// The coin glow inputs of `DrawItemCoin` (the fade and the disco colour; the caller's glow state, as in 8d3b).
    pub g_fade: u8,
    pub disco: [i32; 3],
}

/// The client-kept state of the buttons (`_lastHovered`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonsState {
    /// The index hovered in the last frame (-1 for none).
    pub last_hovered: i32,
}

impl Default for ButtonsState {
    fn default() -> Self {
        ButtonsState { last_hovered: -1 }
    }
}

impl ButtonsState {
    /// `Close()` (NPCChatPanel.cs 269): `_lastHovered = -1`.
    pub fn close(&mut self) {
        self.last_hovered = -1;
    }
}

/// The out values of one draw.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ButtonsOut {
    /// `LocalPlayer.mouseInterface = true`: a hovered button and `IgnoreMouseInterface` is off.
    pub mouse_interface: bool,
    /// `LocalPlayer.releaseUseItem = false`: the same condition as `mouse_interface`.
    pub release_use_item: bool,
    /// `Interact()` on the clicked choice: `(index, kind)`. It also clears `Main.mouseLeftRelease` (no second click this frame).
    pub interact: Option<(usize, i32)>,
    /// The hovered index (`num2`), set for a hover even under `IgnoreMouseInterface` (vanilla sets it before the check).
    pub hovered: Option<usize>,
    /// `SoundEngine.PlaySound(12)` this frame.
    pub sound: bool,
    /// The button rectangles `[x, y, w, 22]` in order (the hit test rectangles, before any hover offset).
    pub rects: Vec<[i32; 4]>,
    /// A label whose tags the parser refused (a blocked tag): nothing is drawn for it and its width is 0 in the layout.
    pub blocked_label: Option<usize>,
    /// `UILinkPointNavigator.SetPosition(2500 + num, rectangle.Center)` for each button, in order (NPCChatPanel.cs 134; added by
    /// 9c6). The position is the hit rectangle's centre before the hover offset; the caller converts it with `set_position`.
    pub link_points: Vec<LinkPointOut>,
    /// `Shortcuts.NPCCHAT_ButtonsNew = true` (NPCChatPanel.cs 90), set on every draw.
    pub npcchat_new: bool,
    /// `Shortcuts.NPCCHAT_ButtonsCount = _interactions.Count` (NPCChatPanel.cs 91).
    pub npcchat_count: i32,
}

/// `DrawButtons` (NPCChatPanel.cs 88-162) for the caller's choices. Returns the out events and the rectangles; the client state
/// (`state.last_hovered`) is updated as vanilla's `_lastHovered` (the sound rule at 157-161).
pub fn draw_choice_buttons(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, input: &ButtonsIn, state: &mut ButtonsState) -> Result<ButtonsOut, SlotDrawError> {
    let mut out = ButtonsOut { npcchat_new: true, npcchat_count: input.choices.len() as i32, ..Default::default() };
    let lines = button_lines(input.choices.len());
    let [px, py, _pw, ph] = input.panel;
    // vector = panelArea.BottomLeft() + (30, -22 * lines + max(0, 2 * (lines - 1)) - 4).
    let base_x = px + 30;
    let base_y = py + ph - ROW_HEIGHT * lines + 0.max(2 * (lines - 1)) - 4;
    let mut release = input.mouse_left_release;
    let mut hovered: i32 = -1;
    let (mut rx, mut ry) = (base_x, base_y);
    for (num, c) in input.choices.iter().enumerate() {
        if num % PER_LINE == 0 {
            rx = base_x;
            ry = (num / PER_LINE) as i32 * ROW_HEIGHT + base_y;
        }
        let b = input.mouse_text_color;
        let chat: Rgba = c.chat_color.unwrap_or([b, ((b as f64 / 1.1) as i32) as u8, b / 2, b]);
        let font = fonts.font(FontId::MouseText);
        let size = match string_size_of_text(font, &c.label, [SCALE_IDLE, SCALE_IDLE], -1.0, false) {
            Ok(s) => Some(s),
            Err(_) => {
                out.blocked_label = out.blocked_label.or(Some(num));
                None
            }
        };
        let [sx0, sy0] = size.unwrap_or([0.0, 0.0]);
        // num4: the width cap, then rectangle.Width = (int)(stringSize.X * num4).
        let num4 = if sx0 > LABEL_CAP { LABEL_CAP / sx0 } else { 1.0 };
        let rw = (sx0 * num4) as i32;
        let rect = [rx, ry, rw, ROW_HEIGHT];
        out.rects.push(rect);
        // NPCChatPanel.cs 134: the centre of `rectangle` (X + Width / 2, Y + Height / 2, integer division as XNA's Center).
        out.link_points.push(LinkPointOut { id: 2500 + num as i32, position: [(rx + rw / 2) as f32, (ry + ROW_HEIGHT / 2) as f32] });
        let hover = input.mouse[0] >= rx && input.mouse[0] < rx + rw && input.mouse[1] >= ry && input.mouse[1] < ry + ROW_HEIGHT;
        let scale_base = if hover { SCALE_HOVER } else { SCALE_IDLE };
        let scale = scale_base * num4;
        // origin = (0, stringSize.Y * 0.5) at the idle size, before the hover enlargement.
        let origin = [0.0, sy0 * 0.5];
        let base_color = if hover { BROWN } else { BLACK };
        // vector3 = (rectangle.Left, rectangle.Center.Y): Center.Y is Y + Height / 2 with integer division.
        let mut pos = [rx as f32, (ry + ROW_HEIGHT / 2) as f32];
        let mut size_x = sx0;
        if hover {
            pos[0] -= ((SCALE_HOVER - SCALE_IDLE) * rw as f32 * 0.5) as i32 as f32;
            size_x *= SCALE_HOVER / SCALE_IDLE;
            hovered = num as i32;
        }
        let mut rx_after = rx + rw + BUTTON_GAP;
        if size.is_some() {
            draw_colored_string_shadow(batch, fonts, FontId::MouseText, &c.label, pos, base_color, 0.0, origin, [scale, scale], -1.0, 2.0).map_err(SlotDrawError::Ui)?;
            draw_colored_string(batch, fonts, FontId::MouseText, &c.label, pos, chat, 0.0, origin, [scale, scale], -1.0, false).map_err(SlotDrawError::Ui)?;
        }
        if c.show_exclamation && size.is_some() {
            // Utils.DrawNotificationIcon at vector3 + (stringSize.X * num4 + 8, 0); the size is the post-hover one (vanilla).
            notification_icon(batch, assets, [pos[0] + size_x * num4 + 8.0, pos[1]], input.time_hourly)?;
        }
        if c.coin_value > 0 && size.is_some() {
            let split = terraria_rs::item_sorting::coins_split(c.coin_value);
            draw_money_horizontal(batch, assets, fonts, (rx_after - 45) as f32, (ry - 44) as f32, split, input.g_fade, input.disco)?;
            rx_after += COIN_BLOCK;
        }
        rx = rx_after;
        if !input.ignore_mouse_interface && hover {
            out.mouse_interface = true;
            out.release_use_item = true;
            if input.mouse_left && release {
                release = false;
                out.interact = Some((num, c.kind));
            }
        }
    }
    // The sound (157-161): on a hover change, and with a gamepad only when something is hovered.
    if state.last_hovered != hovered && (!input.using_gamepad || hovered != -1) {
        out.sound = true;
    }
    state.last_hovered = hovered;
    out.hovered = if hovered >= 0 { Some(hovered as usize) } else { None };
    Ok(out)
}

fn ui<T>(r: Result<T, UiError>) -> Result<T, SlotDrawError> {
    r.map_err(SlotDrawError::Ui)
}

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `ItemSlot.DrawMoney(sb, "", shopx, shopy, coins, horizontal: true)` (ItemSlot.cs 3686-3707) with no savings: four coins from
/// the platinum down, `24` px apart, at `shopx + 24 i + 45`, `shopy + 50`; the count text `(x - 11, y + lineSpacing * 0.75)` at 0.75.
/// The label is `""` (nothing drawn), so the coin row starts at `shopx + 45`. Coin frame 0, no offset, stack scale 1.
#[allow(clippy::too_many_arguments)]
pub fn draw_money_horizontal(batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, shopx: f32, shopy: f32, split: [i32; 4], g_fade: u8, disco: [i32; 3]) -> Result<(), SlotDrawError> {
    let ls = fonts.font(FontId::ItemStack).line_spacing as f32;
    for i in 0..4usize {
        let count = split[3 - i].min(999);
        let vx = shopx + (24 * i) as f32 + 45.0;
        let vy = shopy + 50.0;
        draw_item_coin(batch, assets, 74 - i as i32, 0, [vx, vy], 1.0, 1024.0, WHITE, 0, g_fade, disco, 1.0)?;
        ui(draw_border_string_four_way(batch, fonts, FontId::ItemStack, &u16s(&count.to_string()), vx - 11.0, vy + ls * 0.75, WHITE, BLACK, [0.0, ls], 0.75))?;
    }
    Ok(())
}

/// `Utils.DrawNotificationIcon(sb, position, 0f)` (Utils.cs 445-465) in UI space: the icon at `position` (no world conversion),
/// its rotation 0 (the multiplier is 0), its colour white and the half-alpha lerp by the hourly clock.
pub(crate) fn notification_icon(batch: &mut UiBatch, assets: &Assets, pos: [f32; 2], time_hourly: f32) -> Result<(), SlotDrawError> {
    let tex = assets.get(QUICK_ICON);
    let a = std::f32::consts::PI * 2.0 * (time_hourly % 1.0);
    let amount = (a as f64).sin() as f32 * 0.5 + 0.5;
    let color = color_lerp(WHITE, [255, 255, 255, 127], amount);
    let origin = [(tex.size[0] / 2) as f32, tex.size[1] as f32 - 4.0];
    ui(batch.draw(tex.id, tex.size, None, Dst::Pos(pos), color, 0.0, origin, [1.0, 1.0], 0, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coin::add_coin_textures;
    use crate::mouse_text::test_support::{assets as base_assets, fonts};
    use crate::npc_chat_panel::panel_rect;
    use trs_render::{Blend, SpriteSampler};

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn assets() -> Assets {
        let mut a = base_assets();
        a.add(QUICK_ICON, 20, 20);
        add_coin_textures(&mut a);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn choice(kind: i32, label: &str) -> Choice {
        Choice { kind, label: u(label), show_exclamation: false, coin_value: 0, chat_color: None }
    }

    /// A panel for `count` choices (one text line), at the 1024 screen.
    fn panel(count: usize) -> [i32; 4] {
        panel_rect(1024, 1, button_lines(count))
    }

    fn input<'a>(panel: [i32; 4], choices: &'a [Choice]) -> ButtonsIn<'a> {
        ButtonsIn {
            panel,
            choices,
            mouse: [0, 0],
            mouse_text_color: 255,
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
            using_gamepad: false,
            time_hourly: 0.25,
            g_fade: 255,
            disco: [0, 0, 0],
        }
    }

    #[test]
    fn each_button_records_its_centre_as_point_2500_plus_its_index() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let choices: Vec<Choice> = (0..5).map(|i| choice(i, "Shop")).collect();
        let p = panel(choices.len());
        let mut batch = begun();
        let mut st = ButtonsState::default();
        let out = draw_choice_buttons(&mut batch, &a, &f, &input(p, &choices), &mut st).unwrap();
        assert_eq!(out.link_points.len(), 5);
        assert!(out.npcchat_new);
        assert_eq!(out.npcchat_count, 5);
        for (i, lp) in out.link_points.iter().enumerate() {
            let r = out.rects[i];
            assert_eq!(lp.id, 2500 + i as i32);
            assert_eq!(lp.position, [(r[0] + r[2] / 2) as f32, (r[1] + ROW_HEIGHT / 2) as f32]);
            // The stored value at the three UI scales is the position times the scale (LinkPointOut::stored, cs 479).
            for scale in [1.0_f32, 1.5, 2.0] {
                assert_eq!(lp.stored(scale), [lp.position[0] * scale, lp.position[1] * scale]);
            }
        }
        // Row two starts 22 lower: the fifth button's centre y is the first row's plus 22.
        assert_eq!(out.link_points[4].position[1], out.link_points[0].position[1] + ROW_HEIGHT as f32);
    }

    #[test]
    fn rows_of_four_start_from_the_panel_bottom_and_wrap() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let choices: Vec<Choice> = (0..5).map(|i| choice(i, "Shop")).collect();
        let p = panel(choices.len()); // 2 lines: [262, 100, 500, 122]
        assert_eq!(p, [262, 100, 500, 122]);
        let mut batch = begun();
        let mut st = ButtonsState::default();
        let out = draw_choice_buttons(&mut batch, &a, &f, &input(p, &choices), &mut st).unwrap();
        // The first row: bottom (222) - 44 + 2 - 4 = 176; the second row 22 lower; x = panel.x + 30.
        assert_eq!(out.rects[0][0], 292);
        assert_eq!(out.rects[0][1], 176);
        assert_eq!(out.rects[4][1], 198);
        assert_eq!(out.rects[4][0], 292, "the fifth choice wraps to the first column");
        // The next button in a row starts at the previous one's end plus 30.
        assert_eq!(out.rects[1][0], out.rects[0][0] + out.rects[0][2] + BUTTON_GAP);
        assert!(out.rects.iter().all(|r| r[3] == ROW_HEIGHT));
    }

    #[test]
    fn a_hover_claims_the_mouse_sets_the_index_and_plays_the_sound_once() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let choices = vec![choice(7, "Shop"), choice(8, "Talk")];
        let p = panel(choices.len());
        let mut batch = begun();
        let mut st = ButtonsState::default();
        let first = draw_choice_buttons(&mut batch, &a, &f, &input(p, &choices), &mut st).unwrap();
        let r = first.rects[1];
        let mut i = input(p, &choices);
        i.mouse = [r[0] + 1, r[1] + 1];
        let mut batch = begun();
        let out = draw_choice_buttons(&mut batch, &a, &f, &i, &mut st).unwrap();
        assert_eq!(out.hovered, Some(1));
        assert!(out.mouse_interface && out.release_use_item);
        assert!(out.sound, "the hover changed from -1 to 1");
        assert_eq!(st.last_hovered, 1);
        // The same hover again: no new sound.
        let again = draw_choice_buttons(&mut begun(), &a, &f, &i, &mut st).unwrap();
        assert!(!again.sound);
        // The right and bottom edges are outside the button (half-open).
        i.mouse = [r[0] + r[2], r[1]];
        let out = draw_choice_buttons(&mut begun(), &a, &f, &i, &mut st).unwrap();
        assert_eq!(out.hovered, None);
        assert!(!out.mouse_interface);
    }

    #[test]
    fn a_click_on_the_hovered_button_is_one_interact_event() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let choices = vec![choice(7, "Shop"), choice(8, "Talk")];
        let p = panel(choices.len());
        let mut st = ButtonsState::default();
        let first = draw_choice_buttons(&mut begun(), &a, &f, &input(p, &choices), &mut st).unwrap();
        let r = first.rects[1];
        let mut i = input(p, &choices);
        i.mouse = [r[0] + 1, r[1] + 1];
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = draw_choice_buttons(&mut begun(), &a, &f, &i, &mut st).unwrap();
        assert_eq!(out.interact, Some((1, 8)), "the event carries the index and the caller's kind");
        // The click ran once: `mouseLeftRelease` is cleared, so a second hover in the same frame does not fire.
        i.mouse_left_release = false;
        let next = draw_choice_buttons(&mut begun(), &a, &f, &i, &mut st).unwrap();
        assert_eq!(next.interact, None);
    }

    #[test]
    fn ignore_mouse_interface_keeps_the_hover_but_no_claim_or_click() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let choices = vec![choice(1, "Shop")];
        let p = panel(1);
        let mut st = ButtonsState::default();
        let first = draw_choice_buttons(&mut begun(), &a, &f, &input(p, &choices), &mut st).unwrap();
        let r = first.rects[0];
        let mut i = input(p, &choices);
        i.mouse = [r[0] + 1, r[1] + 1];
        i.ignore_mouse_interface = true;
        i.mouse_left = true;
        i.mouse_left_release = true;
        let out = draw_choice_buttons(&mut begun(), &a, &f, &i, &mut st).unwrap();
        assert_eq!(out.hovered, Some(0), "vanilla sets num2 before the ignore check");
        assert!(!out.mouse_interface && !out.release_use_item);
        assert_eq!(out.interact, None);
    }

    #[test]
    fn the_gamepad_plays_no_sound_when_nothing_is_hovered() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let choices = vec![choice(1, "Shop")];
        let p = panel(1);
        let mut st = ButtonsState { last_hovered: 0 };
        let mut i = input(p, &choices);
        i.using_gamepad = true;
        let out = draw_choice_buttons(&mut begun(), &a, &f, &i, &mut st).unwrap();
        assert!(!out.sound);
        assert_eq!(st.last_hovered, -1);
        st.close();
        assert_eq!(st.last_hovered, -1);
    }

    #[test]
    fn the_exclamation_is_one_sprite_and_coins_add_their_draws() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let plain = vec![choice(1, "Shop")];
        let mut icon = plain.clone();
        icon[0].show_exclamation = true;
        let mut coins = plain.clone();
        coins[0].coin_value = 1234;
        let p = panel(1);
        let count = |c: &[Choice]| {
            let mut st = ButtonsState::default();
            let mut b = begun();
            draw_choice_buttons(&mut b, &a, &f, &input(p, c), &mut st).unwrap();
            (b.sprites().len(), b.calls().len())
        };
        let (base_s, base_c) = count(&plain);
        let (icon_s, _) = count(&icon);
        assert_eq!(icon_s, base_s + 1, "the notification icon is one sprite");
        let (coin_s, coin_c) = count(&coins);
        // Four coins (a sprite each) and four count texts (calls) are added.
        assert!(coin_s >= base_s + 4, "coin sprites: {base_s} -> {coin_s}");
        assert!(coin_c > base_c);
        // A zero coin value draws no coins.
        let zero = vec![choice(1, "Shop")];
        assert_eq!(count(&zero), (base_s, base_c));
    }

    #[test]
    fn the_default_chat_colour_follows_the_mouse_text_colour() {
        // (b, (int)(b / 1.1), b / 2, b) at b = 255: (255, 231, 127, 255).
        let b: u8 = 255;
        let c: Rgba = [b, ((b as f64 / 1.1) as i32) as u8, b / 2, b];
        assert_eq!(c, [255, 231, 127, 255]);
    }

    #[test]
    fn a_blocked_label_is_reported_and_drawn_nothing() {
        let a = assets();
        let f = fonts(&mut a.clone());
        // An item tag with a negative id is blocked (chat.rs, Item.netDefaults): the label draws nothing.
        let choices = vec![choice(1, "[i:-1] item"), choice(2, "Talk")];
        let p = panel(2);
        let mut st = ButtonsState::default();
        let out = draw_choice_buttons(&mut begun(), &a, &f, &input(p, &choices), &mut st).unwrap();
        assert_eq!(out.blocked_label, Some(0));
        assert_eq!(out.rects[0][2], 0, "a blocked label has no width");
        assert!(out.rects[1][2] > 0);
    }
}
