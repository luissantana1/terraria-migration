//! The player chat box `Main.DrawPlayerChat` (Main.cs 41809-41886, the drawing part; the caller is layer 34, 8e2n). Compile-only (8e2i).
//!
//! The background is the `TextBack` strip (100 alpha, tiled as 400 then 300 pieces up to `screenWidth - 300`), the text is the
//! typed string with the composition string (IME, `SERVER_MESSAGE` colour) and the `|` caret, drawn with the shadow at
//! `(88, screenHeight - 30)`; the hovered snippet gets `OnHover` and `OnClick` as out events.
//!
//! Client-only UI state: `ChatBoxState` (the blinker count and state; the vanilla fields `textBlinkerCount`, `textBlinkerState`).
//! Caller inputs: the open flag (`drawingPlayerChat`, decision 4 of 8e2: an input here), the typed text (`chatText`), the IME
//! composition (empty until the platform text input is decided, 8e2 decision 7), the screen size, the mouse.
//! Vanilla difference check: NONE in the drawing. `HandleIME` (the platform call) and `SetIMEPanelAnchor` are out events here.

use crate::chat::{parse_message, string_size, ChatError, Snippet, BLACK, WHITE};
use crate::chat_message::SERVER_MESSAGE;
use crate::draw::Assets;
use crate::textdraw::{draw_snippets, draw_snippets_shadow, layout, FontId, TextFonts, TextInput};
use trs_render::ui::{UiBatch, UiError};

/// The `TextBack` texture. Pristine `AssetInitializer.cs` 861 loads `LoadAsset<Texture2D>("Images\\Text_Back")`, so the port's name
/// is `Images/Text_Back` (checked 2026-12-16; the probe's draw record `DrawPlayerChat` uses the same name, 500x32).
pub const TEXT_BACK: &str = "Images/Text_Back";
/// `new Color(100, 100, 100, 100)`: the background's colour.
pub const BACK_COLOR: [u8; 4] = [100, 100, 100, 100];
/// The blinker: the state flips every 20 drawn frames (`textBlinkerCount >= 20`).
pub const BLINK_TICKS: i32 = 20;

/// The client-kept blinker (UI only, never in the snapshot). `count` is `textBlinkerCount`, `state` is `textBlinkerState` (0 or 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChatBoxState {
    pub count: i32,
    pub state: i32,
}

impl ChatBoxState {
    /// The blinker step of one drawn frame (`textBlinkerCount++`, then the flip at 20 and the reset of the count).
    pub fn tick(&mut self) {
        self.count += 1;
        if self.count >= BLINK_TICKS {
            self.state = if self.state == 0 { 1 } else { 0 };
            self.count = 0;
        }
    }
}

/// One background piece: the source rectangle `[x, y, w, h]` in the texture and the x it is drawn at (y is `screenHeight - 36`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackPiece {
    pub src: [i32; 4],
    pub x: i32,
}

/// The tiling of the background (Main.cs 41826-41849). For `screen_width > 800`: the first piece (the texture less 100 px) at x 78, then the strip from
/// x 478 in 300 px pieces, the last one (`num` left, at most 300) as the source's right end. At 800 and under: one whole piece.
pub fn back_pieces(screen_width: i32, tex_w: i32, tex_h: i32) -> Vec<BackPiece> {
    let mut out = Vec::new();
    if screen_width > 800 {
        let mut num = screen_width - 300;
        let mut num2 = 78;
        out.push(BackPiece { src: [0, 0, tex_w - 100, tex_h], x: num2 });
        num -= 400;
        num2 += 400;
        while num > 0 {
            if num > 300 {
                out.push(BackPiece { src: [100, 0, tex_w - 200, tex_h], x: num2 });
                num -= 300;
                num2 += 300;
            } else {
                out.push(BackPiece { src: [tex_w - num, 0, num, tex_h], x: num2 });
                num = 0;
            }
        }
    } else {
        out.push(BackPiece { src: [0, 0, tex_w, tex_h], x: 78 });
    }
    out
}

/// The text line of the box before the draw: the parsed typed text (`ParseMessage(text, White)`), then its width (`GetStringSize`,
/// the x of the IME anchor), then the composition (if any, in the IME colour) and the caret (if the blinker is on). Returns the
/// snippets to draw and the width of the typed part only.
pub fn box_line(fonts: &TextFonts, chat_text: &[u16], composition: &[u16], caret_on: bool) -> Result<(Vec<Snippet>, f32), ChatError> {
    let mut list = parse_message(chat_text, WHITE)?;
    let width = string_size(&layout(fonts, FontId::MouseText, &list, [1.0, 1.0], -1.0))[0];
    if !composition.is_empty() {
        list.push(Snippet::text(composition, SERVER_MESSAGE));
    }
    if caret_on {
        list.push(Snippet::text(&[b'|' as u16], WHITE));
    }
    Ok((list, width))
}

/// The inputs of one `DrawPlayerChat` call.
#[derive(Clone, Copy, Debug)]
pub struct ChatBoxIn<'a> {
    /// `drawingPlayerChat` (the open flag, an input).
    pub drawing_player_chat: bool,
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen_width: i32,
    pub screen_height: i32,
    /// `chatText`: the typed text (the client's value, passed in).
    pub chat_text: &'a [u16],
    /// The IME composition string (empty until the platform text input is decided, 8e2 decision 7).
    pub composition: &'a [u16],
    /// The mouse (`Main.mouseTextColor`, `mouseX`, `mouseY`, `GlobalTimeWrappedHourly`).
    pub text: TextInput,
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
}

/// The out event of a hovered snippet in the box: `OnHover()`, and `OnClick()` on a click. The box does NOT claim the mouse
/// interface (vanilla sets `mouseInterface` only in the chat monitor).
#[derive(Clone, Debug, PartialEq)]
pub struct BoxHoverOut {
    pub snippet_index: usize,
    pub snippet: Snippet,
    pub click: bool,
}

/// The out events of one call.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatBoxOut {
    /// `PlayerInput.WritingText = true` (set when the box is open).
    pub writing_text: bool,
    /// `SetIMEPanelAnchor((88 + x, screenHeight - 36), 0)`: `Some` when the box is open.
    pub ime_anchor: Option<[f32; 2]>,
    pub hover: Option<BoxHoverOut>,
}

/// The error of the box: the parse (a blocked tag) or the draw.
#[derive(Debug)]
pub enum ChatBoxError {
    Chat(ChatError),
    Ui(UiError),
}

impl From<ChatError> for ChatBoxError {
    fn from(e: ChatError) -> Self {
        ChatBoxError::Chat(e)
    }
}

impl From<UiError> for ChatBoxError {
    fn from(e: UiError) -> Self {
        ChatBoxError::Ui(e)
    }
}

/// `Main.DrawPlayerChat` (the drawing part). When the box is closed nothing is drawn or ticked, and the out events are empty.
/// `state` is the client-kept blinker. The caller runs the monitor's `DrawChat` after this (layer 34, 8e2n).
pub fn draw_player_chat(batch: &mut UiBatch, fonts: &TextFonts, assets: &Assets, state: &mut ChatBoxState, input: &ChatBoxIn) -> Result<ChatBoxOut, ChatBoxError> {
    let mut out = ChatBoxOut { writing_text: false, ime_anchor: None, hover: None };
    if !input.drawing_player_chat {
        return Ok(out);
    }
    out.writing_text = true;
    state.tick();
    let back = assets.get(TEXT_BACK);
    let back_y = (input.screen_height - 36) as f32;
    for p in back_pieces(input.screen_width, back.size[0] as i32, back.size[1] as i32) {
        batch.draw_at(back.id, back.size, Some(p.src), [p.x as f32, back_y], BACK_COLOR, 0.0, [0.0, 0.0], [1.0, 1.0], 0, 0.0)?;
    }
    let (list, width) = box_line(fonts, input.chat_text, input.composition, state.state == 1)?;
    out.ime_anchor = Some([88.0 + width, back_y]);
    let position = [88.0, (input.screen_height - 30) as f32];
    let laid = layout(fonts, FontId::MouseText, &list, [1.0, 1.0], -1.0);
    draw_snippets_shadow(batch, fonts, FontId::MouseText, &laid, position, BLACK, 0.0, [0.0, 0.0], [1.0, 1.0], 2.0, &input.text)?;
    let hit = draw_snippets(batch, fonts, FontId::MouseText, &laid, position, 0.0, [0.0, 0.0], [1.0, 1.0], None, &input.text)?;
    if hit >= 0 && !input.ignore_mouse_interface {
        let idx = hit as usize;
        out.hover = Some(BoxHoverOut { snippet_index: idx, snippet: list[idx].clone(), click: input.mouse_left && input.mouse_left_release });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_text::test_support::{assets, fonts};

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn the_blinker_flips_every_20_frames_and_resets_its_count() {
        let mut s = ChatBoxState::default();
        for _ in 0..19 {
            s.tick();
        }
        assert_eq!((s.count, s.state), (19, 0));
        s.tick();
        assert_eq!((s.count, s.state), (0, 1), "the 20th frame flips to 1");
        for _ in 0..20 {
            s.tick();
        }
        assert_eq!((s.count, s.state), (0, 0), "and back to 0 after 20 more");
    }

    #[test]
    fn the_background_at_1024_is_400_then_300_then_the_last_24_px() {
        let p = back_pieces(1024, 500, 24);
        assert_eq!(p.len(), 3);
        assert_eq!(p[0], BackPiece { src: [0, 0, 400, 24], x: 78 });
        assert_eq!(p[1], BackPiece { src: [100, 0, 300, 24], x: 478 });
        assert_eq!(p[2], BackPiece { src: [476, 0, 24, 24], x: 778 }, "the source's right end: x = W - 24, width 24");
        // The strip covers 78 to 78 + (screenWidth - 300) = 802.
        let end = p[2].x + p[2].src[2];
        assert_eq!(end, 78 + (1024 - 300));
    }

    #[test]
    fn at_800_and_under_one_whole_piece_at_78() {
        assert_eq!(back_pieces(800, 500, 24), vec![BackPiece { src: [0, 0, 500, 24], x: 78 }]);
        assert_eq!(back_pieces(640, 500, 24), vec![BackPiece { src: [0, 0, 500, 24], x: 78 }]);
    }

    #[test]
    fn the_wide_box_strip_for_1920_ends_at_78_plus_the_strip_width() {
        let p = back_pieces(1920, 500, 24);
        let last = p.last().unwrap();
        assert_eq!(last.x + last.src[2], 78 + (1920 - 300), "the strip ends at 78 + (screenWidth - 300)");
        assert!(p.iter().skip(1).take(p.len() - 2).all(|b| b.src[2] == 300), "the middle pieces are 300 px");
    }

    #[test]
    fn the_line_is_the_typed_text_then_the_composition_then_the_caret() {
        let mut a = assets();
        let f = fonts(&mut a);
        let (plain, w) = box_line(&f, &u("abc"), &[], false).unwrap();
        assert_eq!(plain.len(), 1);
        assert_eq!(w, 18.0, "three 6 px characters in the mouse-text fixture");
        let (full, w2) = box_line(&f, &u("abc"), &u("xy"), true).unwrap();
        let texts: Vec<String> = full.iter().map(|s| String::from_utf16_lossy(&s.text)).collect();
        assert_eq!(texts.last().map(String::as_str), Some("|"));
        assert_eq!(texts[texts.len() - 2], "xy", "the composition sits before the caret");
        assert_eq!(full[texts.len() - 2].color, SERVER_MESSAGE, "the composition colour is the server message colour");
        assert_eq!(w2, w, "the anchor width counts the typed text only");
    }

    #[test]
    fn a_closed_box_draws_nothing_and_does_not_tick() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut batch = UiBatch::new();
        let mut state = ChatBoxState { count: 5, state: 1 };
        let input = ChatBoxIn {
            drawing_player_chat: false,
            screen_width: 1024,
            screen_height: 600,
            chat_text: &u("abc"),
            composition: &[],
            text: TextInput::default(),
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
        };
        let out = draw_player_chat(&mut batch, &f, &a, &mut state, &input);
        // Closed: returns before the texture is read, so no panic on the missing texture.
        let out = out.unwrap();
        assert!(!out.writing_text && out.ime_anchor.is_none() && out.hover.is_none());
        assert_eq!(state, ChatBoxState { count: 5, state: 1 }, "no blinker step while closed");
    }
}
