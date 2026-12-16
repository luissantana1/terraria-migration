//! The sign panel (plan 70, 8e3f): the `GUIChatDraw` gate (Main.cs 47718-47735: `npcChatText != "" || sign != -1`, and not
//! `editChest`), the sign branch of `NPCChatPanel.DrawText` (NPCChatPanel.cs 238-264: the IME composition, the 460 wrap rule, the
//! caret at 20-tick steps), the sign text edit (`Main.InputTextSign`, 19987-19997, and `InputTextSignCancel` 20019-20027), and
//! `SubmitSignText` (Main.cs 41575-41585). The sign's own lines are drawn by 8e3b (`draw_npc_chat_panel`, the same text path); the
//! caret is drawn after them by `draw_sign_caret`, which the caller runs before the choice buttons (the vanilla order).
//!
//! Caller inputs (not in the snapshot): the sign text (`sign[player.sign].text`, decision 6), the text input results (the
//! `GetInputText` result, `inputTextEnter` and `inputTextEscape`), the virtual keyboard's ownership, the IME composition string and
//! its colour, `netMode`. The snapshot carries only the sign index (`player.sign`) and the chest rename gate (`editChest`).
//!
//! Client-kept UI state (not in the snapshot): `Main.editSign`, `NPCChatPanel.textBlinkerCount` and `textBlinkerState` (the caret
//! blink; the NPC chat path never touches them, 8e3b correction), and `blockKey` (the escape guard, an out event here). Out events
//! never performed here: `HandleIME`, `PlayerInput.WritingText`, `SetIMEPanelAnchor`, `Sign.TextSign` and the net message 47.

use trs_render::ui::UiBatch;

use crate::chat::Rgba;
use crate::npc_chat_panel::{LINE_HEIGHT, WRAP_WIDTH};
use crate::slot::SlotDrawError;
use crate::textdraw::{draw_with_shadow, measure, FontId, TextFonts, TextInput};

/// `++textBlinkerCount >= 20`: the caret toggles every 20 ticks.
pub const CARET_TICKS: i32 = 20;
/// `SetIMEPanelAnchor(vector2 + (0, 54), 0)`.
pub const IME_ANCHOR_OFFSET: f32 = 54.0;

/// `GUIChatDraw` (Main.cs 47722-47727): the panel is drawn when there is NPC chat text or an open sign, and not while a chest is
/// being renamed (`editChest`). The try and catch of vanilla are not modelled: an error from the draw propagates (the caller).
pub fn gui_chat_draw_gate(npc_chat_text_empty: bool, sign_open: bool, edit_chest: bool) -> bool {
    (!npc_chat_text_empty || sign_open) && !edit_chest
}

/// `NPCChatPanel`'s caret blink (client-kept UI state): `textBlinkerCount` and `textBlinkerState`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SignCaret {
    pub blinker_count: i32,
    pub blinker_state: i32,
}

/// The inputs of the caret part of the sign draw (after the lines of 8e3b).
pub struct SignCaretIn<'a> {
    /// `Main.editSign`: the caret and the composition show only while editing.
    pub edit_sign: bool,
    /// `textArea.TopLeft() + (20, 20)`: the text origin.
    pub text_origin: [f32; 2],
    /// The wrapped lines and their amount (`wrap_text`, 8e3b).
    pub lines: &'a [Option<Vec<u16>>],
    pub amount: usize,
    /// `Platform.IImeService.CompositionString` (`None` or empty: no composition).
    pub composition: Option<&'a [u16]>,
    /// `Main.imeCompositionStringColor`.
    pub ime_color: Rgba,
    /// The text colour of the panel (`textColor`, the caret's colour).
    pub text_color: Rgba,
}

/// The out values of the caret part.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SignCaretOut {
    /// The composition was drawn.
    pub composition_drawn: bool,
    /// `SetIMEPanelAnchor(vector2 + (0, 54), 0)`: the IME panel's anchor (an out event).
    pub ime_anchor: Option<[f32; 2]>,
    /// The caret `|` was drawn at this position.
    pub caret_pos: Option<[f32; 2]>,
}

/// The sign branch of `DrawText` (NPCChatPanel.cs 238-264): nothing when not editing, or when the last line is absent (vanilla
/// `textLines[amount - 1] == null`). The blinker advances only on a draw that reaches the caret.
pub fn draw_sign_caret(batch: &mut UiBatch, fonts: &TextFonts, caret: &mut SignCaret, input: &SignCaretIn) -> Result<SignCaretOut, SlotDrawError> {
    let mut out = SignCaretOut::default();
    if !input.edit_sign || input.amount == 0 {
        return Ok(out);
    }
    let Some(Some(last)) = input.lines.get(input.amount - 1) else {
        return Ok(out);
    };
    let font = FontId::MouseText;
    let origin = input.text_origin;
    // vector2 = vector + (0, (amount - 1) * 30); vector2.X += MeasureString(last line).X.
    let mut v2 = [origin[0] + measure(fonts, font, last)[0], origin[1] + ((input.amount - 1) as i32 * LINE_HEIGHT) as f32];
    if let Some(comp) = input.composition.filter(|c| !c.is_empty()) {
        let x = measure(fonts, font, comp)[0];
        // A composition past the 460 px wrap width starts a new line.
        if x + v2[0] - origin[0] > WRAP_WIDTH as f32 {
            v2 = [origin[0], origin[1] + (input.amount as i32 * LINE_HEIGHT) as f32];
        }
        inner(draw_with_shadow(batch, fonts, font, comp, v2, input.ime_color, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, &TextInput::default()))?;
        out.composition_drawn = true;
        out.ime_anchor = Some([v2[0], v2[1] + IME_ANCHOR_OFFSET]);
        v2[0] += x;
    }
    // ++textBlinkerCount >= 20: toggle the state and reset the count.
    caret.blinker_count += 1;
    if caret.blinker_count >= CARET_TICKS {
        caret.blinker_state = if caret.blinker_state == 0 { 1 } else { 0 };
        caret.blinker_count = 0;
    }
    if caret.blinker_state == 1 {
        inner(draw_with_shadow(batch, fonts, font, &u16s("|"), v2, input.text_color, 0.0, [0.0, 0.0], [1.0, 1.0], -1.0, 2.0, &TextInput::default()))?;
        out.caret_pos = Some(v2);
    }
    Ok(out)
}

/// The `draw_with_shadow` inner result (a blocked tag): a draw error here (the sign text and the caret are plain).
fn inner(r: Result<Result<(), crate::chat::ChatError>, trs_render::ui::UiError>) -> Result<(), SlotDrawError> {
    match r {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(SlotDrawError::Chat(format!("{e:?}"))),
        Err(e) => Err(SlotDrawError::Ui(e)),
    }
}

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// The sign text edit (`Main.InputTextSign` 19987-19997, `InputTextSignCancel` 20019-20027, and the `editSign` clear at 17586-17591).
#[derive(Clone, Copy, Debug)]
pub struct SignEditIn<'a> {
    /// `Main.editSign`.
    pub edit_sign: bool,
    /// `player.sign != -1`.
    pub sign_open: bool,
    /// `sign[player.sign].text` (the escape restores it).
    pub sign_text: &'a [u16],
    /// `Main.npcChatText` now.
    pub npc_chat_text: &'a [u16],
    /// The `GetInputText(npcChatText, allowMultiLine: true)` result, when the input path ran (`None`: the text is unchanged).
    pub typed: Option<&'a [u16]>,
    /// `!CanShowVirtualKeyboard(1) || KeyboardContext != 1` is false: the virtual keyboard owns the input (no text path).
    pub keyboard_blocks: bool,
    /// `inputTextEnter` and `inputTextEscape` of this frame.
    pub input_enter: bool,
    pub input_escape: bool,
}

/// The out events of the edit (never performed here).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SignEditOut {
    /// `editSign = false` (no sign to edit, or the escape).
    pub close_edit: bool,
    /// `blockKey = Escape` (the escape guard, on the escape).
    pub block_escape: bool,
    /// `Main.npcChatText = ...` (the text after the input; the enter adds a newline; the escape restores the sign's text).
    pub npc_chat_text: Option<Vec<u16>>,
    /// `PlayerInput.WritingText = true`.
    pub writing_text: bool,
    /// `instance.HandleIME()`.
    pub handle_ime: bool,
}

/// One frame of the sign edit update (the `editSign` branch of the update, Main.cs 17586-17591, and `InputTextSign`).
pub fn sign_edit_update(input: &SignEditIn) -> SignEditOut {
    let mut out = SignEditOut::default();
    if !input.edit_sign {
        return out;
    }
    if !input.sign_open {
        // `player.sign == -1`: the edit ends without any text write.
        out.close_edit = true;
        return out;
    }
    if input.keyboard_blocks {
        return out;
    }
    out.writing_text = true;
    out.handle_ime = true;
    let mut text = input.typed.unwrap_or(input.npc_chat_text).to_vec();
    if input.input_enter {
        text.push(b'\n' as u16);
    } else if input.input_escape {
        // InputTextSignCancel: the edit ends, the escape guard is set, the text returns to the sign's.
        out.close_edit = true;
        out.block_escape = true;
        text = input.sign_text.to_vec();
    }
    out.npc_chat_text = Some(text);
    out
}

/// `SubmitSignText` (Main.cs 41575-41585): the sound, the sign write with the edited text, the edit end, and the net message 47
/// when `netMode == 1` (the caller's `netMode`).
#[derive(Clone, Debug, PartialEq)]
pub struct SubmitOut {
    /// `SoundEngine.PlaySound(12)`.
    pub sound_12: bool,
    /// `Sign.TextSign(sign, npcChatText)`: the sign index and the text.
    pub sign_write: (i32, Vec<u16>),
    /// `editSign = false`.
    pub close_edit: bool,
    /// `NetMessage.SendData(47, -1, -1, null, sign)`: the sign index, on a client (`netMode == 1`).
    pub net_sign_message: Option<i32>,
}

/// The submit of the sign text.
pub fn submit_sign_text(sign: i32, npc_chat_text: &[u16], net_mode: i32) -> SubmitOut {
    SubmitOut {
        sound_12: true,
        sign_write: (sign, npc_chat_text.to_vec()),
        close_edit: true,
        net_sign_message: if net_mode == 1 { Some(sign) } else { None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse_text::test_support::{assets as base_assets, fonts};
    use trs_render::{Blend, SpriteSampler};

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn lines_of(text: &str) -> (Vec<Option<Vec<u16>>>, usize) {
        (vec![Some(u(text))], 1)
    }

    #[test]
    fn the_gate_is_text_or_sign_and_not_a_chest_rename() {
        let mut rows = Vec::new();
        for text_empty in [true, false] {
            for sign in [false, true] {
                for chest in [false, true] {
                    rows.push(((text_empty, sign, chest), gui_chat_draw_gate(text_empty, sign, chest)));
                }
            }
        }
        // 8 rows: drawn only with (text or sign) and no chest rename.
        let expect = [false, false, true, false, true, false, true, false];
        let got: Vec<bool> = rows.iter().map(|(_, g)| *g).collect();
        assert_eq!(got, expect);
    }

    #[test]
    fn the_caret_blinks_every_twenty_ticks_and_only_while_editing() {
        let a = base_assets();
        let f = fonts(&mut a.clone());
        let (lines, amount) = lines_of("abc");
        let mk = |edit: bool| SignCaretIn {
            edit_sign: edit,
            text_origin: [282.0, 120.0],
            lines: &lines,
            amount,
            composition: None,
            ime_color: [255, 255, 255, 255],
            text_color: [200, 200, 200, 255],
        };
        // Not editing: nothing, and the blinker does not move.
        let mut caret = SignCaret::default();
        let out = draw_sign_caret(&mut begun(), &f, &mut caret, &mk(false)).unwrap();
        assert_eq!(out, SignCaretOut::default());
        assert_eq!(caret, SignCaret::default());
        // Editing: the caret stays off for 19 ticks and shows on the 20th, at the end of "abc".
        for _ in 0..19 {
            let o = draw_sign_caret(&mut begun(), &f, &mut caret, &mk(true)).unwrap();
            assert_eq!(o.caret_pos, None);
        }
        let o = draw_sign_caret(&mut begun(), &f, &mut caret, &mk(true)).unwrap();
        assert_eq!(caret, SignCaret { blinker_count: 0, blinker_state: 1 });
        let w = measure(&f, FontId::MouseText, &u("abc"))[0];
        assert_eq!(o.caret_pos, Some([282.0 + w, 120.0]));
        // The next 20 ticks hide it again.
        for _ in 0..19 {
            draw_sign_caret(&mut begun(), &f, &mut caret, &mk(true)).unwrap();
        }
        assert_eq!(caret.blinker_state, 1);
        let hidden = draw_sign_caret(&mut begun(), &f, &mut caret, &mk(true)).unwrap();
        assert_eq!(caret.blinker_state, 0);
        assert_eq!(hidden.caret_pos, None);
    }

    #[test]
    fn a_composition_follows_the_line_and_moves_the_caret_and_the_ime_anchor() {
        let a = base_assets();
        let f = fonts(&mut a.clone());
        let (lines, amount) = lines_of("abc");
        let comp = u("de");
        let input = SignCaretIn {
            edit_sign: true,
            text_origin: [282.0, 120.0],
            lines: &lines,
            amount,
            composition: Some(comp.as_slice()),
            ime_color: [255, 255, 255, 255],
            text_color: [200, 200, 200, 255],
        };
        // The state is 1 so the caret shows this tick.
        let mut caret = SignCaret { blinker_count: 0, blinker_state: 1 };
        let out = draw_sign_caret(&mut begun(), &f, &mut caret, &input).unwrap();
        let w = measure(&f, FontId::MouseText, &u("abc"))[0];
        let cw = measure(&f, FontId::MouseText, &comp)[0];
        assert!(out.composition_drawn);
        assert_eq!(out.ime_anchor, Some([282.0 + w, 120.0 + 54.0]));
        assert_eq!(out.caret_pos, Some([282.0 + w + cw, 120.0]));
    }

    #[test]
    fn a_composition_past_460_px_starts_a_new_line() {
        let a = base_assets();
        let f = fonts(&mut a.clone());
        // A last line near the wrap width, and a composition long enough to pass 460 px in total.
        let last = u(&"word ".repeat(15));
        let w = measure(&f, FontId::MouseText, &last)[0];
        let mw = measure(&f, FontId::MouseText, &u("m"))[0];
        let k = ((460.0 - w) / mw).ceil() as usize + 2;
        let comp = u(&"m".repeat(k));
        let lines = vec![Some(last)];
        let input = SignCaretIn {
            edit_sign: true,
            text_origin: [282.0, 120.0],
            lines: &lines,
            amount: 1,
            composition: Some(comp.as_slice()),
            ime_color: [255, 255, 255, 255],
            text_color: [200, 200, 200, 255],
        };
        let mut caret = SignCaret { blinker_count: 0, blinker_state: 0 };
        let out = draw_sign_caret(&mut begun(), &f, &mut caret, &input).unwrap();
        assert!(w + measure(&f, FontId::MouseText, &comp)[0] > 460.0, "the fixture passes 460 px");
        // The composition moves to the next line (y + 30), its anchor 54 below that.
        assert_eq!(out.ime_anchor, Some([282.0, 120.0 + 30.0 + 54.0]));
    }

    #[test]
    fn no_last_line_draws_no_caret() {
        let a = base_assets();
        let f = fonts(&mut a.clone());
        let lines: Vec<Option<Vec<u16>>> = vec![None];
        let input = SignCaretIn {
            edit_sign: true,
            text_origin: [0.0, 0.0],
            lines: &lines,
            amount: 1,
            composition: None,
            ime_color: [255, 255, 255, 255],
            text_color: [200, 200, 200, 255],
        };
        let mut caret = SignCaret::default();
        let out = draw_sign_caret(&mut begun(), &f, &mut caret, &input).unwrap();
        assert_eq!(out, SignCaretOut::default());
        assert_eq!(caret, SignCaret::default(), "the blinker does not move without the caret path");
    }

    fn edit<'a>(sign_text: &'a [u16], npc: &'a [u16]) -> SignEditIn<'a> {
        SignEditIn { edit_sign: true, sign_open: true, sign_text, npc_chat_text: npc, typed: None, keyboard_blocks: false, input_enter: false, input_escape: false }
    }

    #[test]
    fn the_edit_writes_the_typed_text_and_enter_adds_a_newline() {
        let sign = u("old");
        let npc = u("old");
        let typed = u("new");
        let mut e = edit(&sign, &npc);
        e.typed = Some(typed.as_slice());
        let out = sign_edit_update(&e);
        assert_eq!(out.npc_chat_text, Some(u("new")));
        assert!(out.writing_text && out.handle_ime);
        assert!(!out.close_edit && !out.block_escape);
        e.input_enter = true;
        let out = sign_edit_update(&e);
        assert_eq!(out.npc_chat_text, Some(u("new\n")));
        // No typed text: the current text stays (plus the newline on enter).
        let mut unchanged = edit(&sign, &npc);
        unchanged.input_enter = true;
        assert_eq!(sign_edit_update(&unchanged).npc_chat_text, Some(u("old\n")));
    }

    #[test]
    fn escape_restores_the_sign_text_and_guards_the_key() {
        let sign = u("sign");
        let npc = u("edited");
        let mut e = edit(&sign, &npc);
        e.input_escape = true;
        let out = sign_edit_update(&e);
        assert!(out.close_edit && out.block_escape);
        assert_eq!(out.npc_chat_text, Some(u("sign")));
    }

    #[test]
    fn no_sign_ends_the_edit_and_the_virtual_keyboard_owns_the_text() {
        let sign = u("");
        let npc = u("x");
        let mut gone = edit(&sign, &npc);
        gone.sign_open = false;
        let out = sign_edit_update(&gone);
        assert!(out.close_edit && out.npc_chat_text.is_none());
        let mut kb = edit(&sign, &npc);
        kb.keyboard_blocks = true;
        kb.typed = Some(npc.as_slice());
        assert_eq!(sign_edit_update(&kb), SignEditOut::default());
        // Not editing: nothing at all.
        let mut idle = edit(&sign, &npc);
        idle.edit_sign = false;
        assert_eq!(sign_edit_update(&idle), SignEditOut::default());
    }

    #[test]
    fn submit_writes_the_sign_and_sends_the_message_only_on_a_client() {
        let out = submit_sign_text(3, &u("hello"), 1);
        assert!(out.sound_12 && out.close_edit);
        assert_eq!(out.sign_write, (3, u("hello")));
        assert_eq!(out.net_sign_message, Some(3));
        let single = submit_sign_text(3, &u("hello"), 0);
        assert_eq!(single.net_sign_message, None);
    }
}
