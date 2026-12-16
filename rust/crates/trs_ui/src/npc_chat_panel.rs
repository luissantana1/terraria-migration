//! The NPC chat panel, frame and text (plan 70, 8e3b): `NPCChatPanel.Draw` (GameContent/UI/NPCChatPanel.cs 52-86) without the
//! choice buttons (8e3c) and the portrait and corner item (8e3d), `PrepareText` (190-195), `DrawText` (217-265) for the NPC path
//! (no sign editing, so no caret), `CanHoldConversation` (278-285), and `TextDisplayCache` (GameContent/UI/TextDisplayCache.cs):
//! `Utils.WordwrapString(text, MouseText, 460, 10)`.
//!
//! Caller inputs (not in the snapshot): the text (`Main.npcChatText` AFTER the managed Dryad and Stardew override, `OverrideChatTextWithShenanigans`,
//! which is managed: decision 1), `talkNPC` (`allowRichText`, decision 5), `sign` open (`CanHoldConversation`, decision 6), the
//! number of choice buttons (8e3c: `ceil(count / 4)` lines), the mouse, `IgnoreMouseInterface`, `mouseTextColor`, and the text
//! input's values (`TextInput`). No client-kept state: the text cache is recomputed each call (same output as vanilla's cache, which
//! only skips the work).

use trs_render::ui::{UiBatch, UiError};

use crate::chat::{Rgba, BLACK};
use crate::draw::Assets;
use crate::fonts::wordwrap_string;
use crate::textdraw::{draw_border_string_four_way, draw_with_shadow, FontId, TextFonts, TextInput};

/// `TextureAssets.ChatBack` (`Images\Chat_Back`, AssetInitializer.cs 864).
pub const CHAT_BACK: &str = "Images/Chat_Back";
/// `Point(500, 500)`: the panel's width is 500 and it is centred (`screenWidth / 2 - 500 / 2`).
pub const PANEL_WIDTH: i32 = 500;
/// The top of the panel (`new Rectangle(..., 100, ...)`).
pub const PANEL_TOP: i32 = 100;
/// One text or button line (`30`).
pub const LINE_HEIGHT: i32 = 30;
/// The strip of the back texture that is drawn at the bottom (`rectangle.Height - 30`, `texture.Height - 30`).
pub const BACK_STRIP: i32 = 30;
/// `Utils.WordwrapString(..., 460, 10, ...)`: the wrap width and the most lines of the NPC text.
pub const WRAP_WIDTH: i32 = 460;
pub const WRAP_LINES: usize = 10;
/// The text starts at `textArea.TopLeft + (20, 20)`.
pub const TEXT_INSET: i32 = 20;

/// `CanHoldConversation`: with no `talkNPC` (`< 0`) the panel stays open only for a sign (`player.sign != -1`).
pub fn can_hold_conversation(talk_npc: i32, sign_open: bool) -> bool {
    if talk_npc < 0 {
        return sign_open;
    }
    true
}

/// The panel's rectangle: `(screenWidth / 2 - 250, 100, 500, 30 + 30 * lines + (30 * buttons + max(0, 2 * (buttons - 1))))`
/// (NPCChatPanel.cs 66-68). `buttons` is `_neededInteractionLines` (8e3c).
pub fn panel_rect(screen_width: i32, text_lines: usize, button_lines: i32) -> [i32; 4] {
    let mut h = LINE_HEIGHT;
    h += LINE_HEIGHT * text_lines as i32;
    h += LINE_HEIGHT * button_lines + 0.max(2 * (button_lines - 1));
    [screen_width / 2 - PANEL_WIDTH / 2, PANEL_TOP, PANEL_WIDTH, h]
}

/// `_neededInteractionLines` from the choice count: `ceil(count / 4)` (`AllowedInteractionsPerLine` = 4, PrepareInteractions).
pub fn button_lines(count: usize) -> i32 {
    count.div_ceil(4) as i32
}

/// The wrapped text: `TextDisplayCache.PrepareCache` (the `MouseText` font, 460 px, 10 lines). `lines` is the amount; the
/// entries past it are `None`.
pub fn wrap_text(fonts: &TextFonts, text: &[u16]) -> (Vec<Option<Vec<u16>>>, usize) {
    wordwrap_string(fonts.font(FontId::MouseText), text, WRAP_WIDTH, WRAP_LINES, false)
}

/// The inputs of one draw of the panel.
pub struct PanelIn<'a> {
    /// `Main.screenWidth`.
    pub screen_width: i32,
    /// `Main.npcChatText` after the managed override.
    pub text: &'a [u16],
    /// `player.talkNPC` (`-1` with no NPC): `allowRichText` is `talkNPC != -1`.
    pub talk_npc: i32,
    /// `player.sign != -1`: the sign panel is open (it keeps the panel up with no NPC).
    pub sign_open: bool,
    /// The choice buttons of 8e3c (their count; the lines are `button_lines(count)`).
    pub button_count: usize,
    /// `Main.mouseTextColor`.
    pub mouse_text_color: u8,
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [i32; 2],
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// The text input values of the rich text (`TextInput`).
    pub text_input: TextInput,
}

/// The out values of one draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelOut {
    /// `Close()` ran (no NPC and no sign): `Main.npcChatText = ""` is the caller's to clear. Nothing was drawn.
    pub close: bool,
    /// The panel rectangle `[x, y, w, h]` (the buttons of 8e3c start from its bottom left). `None` when closed.
    pub rect: Option<[i32; 4]>,
    /// The number of text lines drawn (`AmountOfLines`).
    pub text_lines: usize,
    /// `LocalPlayer.mouseInterface = true`: the mouse is over the panel and `IgnoreMouseInterface` is off.
    pub mouse_interface: bool,
    /// A rich-text line that the tag parser refused (a blocked tag): nothing is drawn for that line. `None` when none.
    pub blocked_line: Option<usize>,
}

/// `NPCChatPanel.Draw` without the buttons, the portrait and the corner item (8e3c, 8e3d), for the NPC text path.
pub fn draw_npc_chat_panel(batch: &mut UiBatch, fonts: &TextFonts, assets: &Assets, input: &PanelIn) -> Result<PanelOut, UiError> {
    if !can_hold_conversation(input.talk_npc, input.sign_open) {
        return Ok(PanelOut { close: true, rect: None, text_lines: 0, mouse_interface: false, blocked_line: None });
    }
    let (lines, amount) = wrap_text(fonts, input.text);
    let rect = panel_rect(input.screen_width, amount, button_lines(input.button_count));
    // color (200, 200, 200, 200) for the back; color2 = (m, m, m, m) with m = (mouseTextColor * 2 + 255) / 3 for the text.
    let back_color: Rgba = [200, 200, 200, 200];
    let m = ((input.mouse_text_color as i32) * 2 + 255) / 3;
    let text_color: Rgba = [m as u8, m as u8, m as u8, m as u8];

    // The back: the top part from the texture's top, and the bottom 30 px strip from the texture's bottom (NPCChatPanel.cs 71-72).
    let back = assets.get(CHAT_BACK);
    let [x, y, w, h] = rect;
    let tex_w = back.size[0] as i32;
    let tex_h = back.size[1] as i32;
    batch.draw_at(back.id, back.size, Some([0, 0, tex_w, h - BACK_STRIP]), [x as f32, y as f32], back_color, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    batch.draw_at(
        back.id,
        back.size,
        Some([0, tex_h - BACK_STRIP, tex_w, BACK_STRIP]),
        [x as f32, (y + h - BACK_STRIP) as f32],
        back_color,
        0.0,
        [0.0, 0.0],
        [1.0, 1.0],
        0,
        0.0,
    )?;

    // DrawText (217-265), the NPC path: rich when talkNPC != -1, the four-way border string otherwise. No caret (only the sign).
    let vx = (x + TEXT_INSET) as f32;
    let vy = (y + TEXT_INSET) as f32;
    let rich = input.talk_npc != -1;
    let mut blocked_line = None;
    for (i, line) in lines.iter().take(amount).enumerate() {
        let Some(text) = line else { continue };
        let pos = [vx, vy + (i as i32 * LINE_HEIGHT) as f32];
        if rich {
            match draw_with_shadow(batch, fonts, FontId::MouseText, text, pos, text_color, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, &input.text_input)? {
                Ok(()) => {}
                Err(_) => blocked_line = blocked_line.or(Some(i)),
            }
        } else {
            draw_border_string_four_way(batch, fonts, FontId::MouseText, text, pos[0], pos[1], text_color, BLACK, [0.0, 0.0], 1.0)?;
        }
    }

    // The mouse rule (NPCChatPanel.cs 81-84): half-open rectangle test, skipped under IgnoreMouseInterface.
    let inside = input.mouse[0] >= x && input.mouse[0] < x + w && input.mouse[1] >= y && input.mouse[1] < y + h;
    let mouse_interface = !input.ignore_mouse_interface && inside;
    Ok(PanelOut { close: false, rect: Some(rect), text_lines: amount, mouse_interface, blocked_line })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_text::test_support::{assets as base_assets, fonts};
    use trs_render::{Blend, SpriteSampler};

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn assets() -> Assets {
        let mut a = base_assets();
        a.add(CHAT_BACK, 500, 120);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn input<'a>(text: &'a [u16]) -> PanelIn<'a> {
        PanelIn {
            screen_width: 1024,
            text,
            talk_npc: 3,
            sign_open: false,
            button_count: 0,
            mouse_text_color: 255,
            mouse: [0, 0],
            ignore_mouse_interface: false,
            text_input: TextInput::default(),
        }
    }

    #[test]
    fn the_panel_is_centred_and_grows_with_text_and_button_lines() {
        // x = 512 - 250 = 262; height = 30 + 30 * 2 + (30 * 2 + 2) = 152 for 2 text lines and 2 button lines.
        assert_eq!(panel_rect(1024, 2, 2), [262, 100, 500, 152]);
        // No buttons: height = 30 + 30 * lines.
        assert_eq!(panel_rect(800, 1, 0), [150, 100, 500, 60]);
        assert_eq!(button_lines(0), 0);
        assert_eq!(button_lines(4), 1);
        assert_eq!(button_lines(5), 2);
    }

    #[test]
    fn with_no_npc_and_no_sign_the_panel_closes_and_draws_nothing() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let mut batch = begun();
        let text = u("hello");
        let mut i = input(&text);
        i.talk_npc = -1;
        let out = draw_npc_chat_panel(&mut batch, &f, &a, &i).unwrap();
        assert!(out.close && out.rect.is_none());
        assert!(batch.sprites().is_empty());
        // A sign keeps it open with no NPC.
        i.sign_open = true;
        let out = draw_npc_chat_panel(&mut batch, &f, &a, &i).unwrap();
        assert!(!out.close && out.rect.is_some());
    }

    #[test]
    fn the_back_is_two_pieces_the_top_and_the_bottom_strip() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let mut batch = begun();
        let text = u("one line");
        let out = draw_npc_chat_panel(&mut batch, &f, &a, &input(&text)).unwrap();
        assert_eq!(out.rect, Some([262, 100, 500, 60]));
        let s = batch.sprites();
        assert_eq!([s[0].dst[0], s[0].dst[1]], [262.0, 100.0]);
        // The second piece sits at the bottom 30 px: y = 100 + 60 - 30 = 130.
        assert_eq!([s[1].dst[0], s[1].dst[1]], [262.0, 130.0]);
        // The back colour is (200, 200, 200, 200): alpha 200/255, premultiplied.
        assert!((s[0].color[3] - 200.0 / 255.0).abs() < 1e-3);
    }

    #[test]
    fn the_text_wraps_at_460_px_and_caps_at_ten_lines() {
        let mut a = assets();
        let f = fonts(&mut a);
        // 6 px per glyph: 460 px is about 76 glyphs a line.
        let short = u("abc def");
        assert_eq!(wrap_text(&f, &short).1, 1);
        let long: Vec<u16> = std::iter::repeat(u("word ")).take(200).flatten().collect();
        let (lines, amount) = wrap_text(&f, &long);
        assert_eq!(amount, WRAP_LINES, "capped at ten lines");
        assert!(lines.iter().all(|l| l.is_some()));
        let fixed = u("line one\nline two");
        assert_eq!(wrap_text(&f, &fixed).1, 2, "a newline is a break");
    }

    #[test]
    fn the_mouse_over_the_panel_claims_the_interface_unless_ignored() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let text = u("hi");
        let mut i = input(&text);
        i.mouse = [300, 120];
        let mut batch = begun();
        assert!(draw_npc_chat_panel(&mut batch, &f, &a, &i).unwrap().mouse_interface);
        // The right and bottom edges are outside (half-open): x = 262 + 500 = 762.
        i.mouse = [762, 120];
        assert!(!draw_npc_chat_panel(&mut batch, &f, &a, &i).unwrap().mouse_interface);
        i.mouse = [300, 120];
        i.ignore_mouse_interface = true;
        assert!(!draw_npc_chat_panel(&mut batch, &f, &a, &i).unwrap().mouse_interface);
    }

    #[test]
    fn plain_and_rich_text_both_draw_the_lines() {
        let a = assets();
        let f = fonts(&mut a.clone());
        let text = u("two\nlines");
        let mut plain = begun();
        let mut i = input(&text);
        i.talk_npc = -1;
        i.sign_open = true;
        let p = draw_npc_chat_panel(&mut plain, &f, &a, &i).unwrap();
        assert_eq!(p.text_lines, 2);
        assert!(plain.sprites().len() > 2);
        let mut rich = begun();
        i.talk_npc = 3;
        i.sign_open = false;
        let r = draw_npc_chat_panel(&mut rich, &f, &a, &i).unwrap();
        assert_eq!(r.text_lines, 2);
        assert_eq!(r.blocked_line, None);
        assert!(rich.sprites().len() > 2);
    }
}
