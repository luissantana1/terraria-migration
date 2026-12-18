//! `RemadeChatMonitor` state (GameContent/UI/Chat/RemadeChatMonitor.cs 11-54, 111-181): the message list (cap 500, newest first),
//! `NewText` intake, `Clear`, `Update` (the width re-wrap and the container timers), and the scroll (`Offset`,
//! `ClampMessageIndex`, `ResetOffset`). Compile-only (8e2f); the draw is 8e2g.
//!
//! Client-only UI state (kept by the client, never in the snapshot): `messages`, `start_chat_line`, `show_count`,
//! `last_chat_width_limit`. Caller inputs: the wrap env (the font, the culture's break rule and `Main.ChatLineWidthLimit`,
//! see `chat_line_width_limit`), the message text (already resolved, 8e2 scope decision 8), the colour, and the scroll
//! offset (the Up and Down keys of `DoUpdate_HandleChat`, 8e2j).

use crate::chat::{ChatError, Kind, Positioned, Rgba, Snippet, BLACK};
use crate::chat_message::{ChatMessageContainer, WrapEnv};
use crate::textdraw::{draw_snippets, draw_snippets_shadow, layout, FontId, TextFonts, TextInput};
use trs_render::ui::{UiBatch, UiError};

/// `MaxMessages` (RemadeChatMonitor.cs 13).
pub const MAX_MESSAGES: usize = 500;

/// `_showCount` set by the constructor (RemadeChatMonitor.cs 25): the number of lines shown at once.
pub const SHOW_COUNT: i32 = 10;

/// `Main.ChatLineWidthLimit` (Main.cs 2921): `(int)((float)screenWidth * (1f / UIScale)) - 320`.
pub fn chat_line_width_limit(screen_width: i32, ui_scale: f32) -> i32 {
    ((screen_width as f32) * (1.0f32 / ui_scale)) as i32 - 320
}

/// The state of `RemadeChatMonitor`. `messages[0]` is the newest (`_messages.Insert(0, ...)`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChatMonitor {
    /// `_showCount`.
    pub show_count: i32,
    /// `_startChatLine`: the first line shown, counted over all lines of all messages (newest first).
    pub start_chat_line: i32,
    /// `_messages`.
    pub messages: Vec<ChatMessageContainer>,
    /// `_lastChatWidthLimit` (0 at the start, as the C# default).
    pub last_chat_width_limit: i32,
}

/// One line of the host's chat monitor (the UI feed, plan 72 10a.7 item 1): the text as sent (`OriginalText`), the colour, the
/// width limit (-1 follows the chat width) and the timer (`_timeLeft`).
#[derive(Clone, Debug, PartialEq)]
pub struct HostLine {
    pub text: Vec<u16>,
    pub color: Rgba,
    pub width_limit_px: i32,
    pub time_left: i32,
}

impl Default for ChatMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatMonitor {
    /// The constructor: `_showCount = 10`, `_startChatLine = 0`, no messages.
    pub fn new() -> Self {
        ChatMonitor { show_count: SHOW_COUNT, start_chat_line: 0, messages: Vec::new(), last_chat_width_limit: 0 }
    }

    /// `NewText(newText, R, G, B)`: the colour is the one given (the C# default is white, `R = G = B = 255`).
    pub fn new_text(&mut self, env: &WrapEnv, text: &[u16], color: Rgba) -> Result<(), ChatError> {
        self.add_new_message(env, text, color, -1)
    }

    /// `NewTextMultiline(text, force, c, WidthLimit)`: `force` has no effect in vanilla; the colour and width limit are given.
    pub fn new_text_multiline(&mut self, env: &WrapEnv, text: &[u16], color: Rgba, width_limit: i32) -> Result<(), ChatError> {
        self.add_new_message(env, text, color, width_limit)
    }

    /// `AddNewMessage(text, color, widthLimitInPixels)`: the message is wrapped now (`SetContents`), inserted at the front,
    /// and the list is cut to `MAX_MESSAGES` (the oldest go). The dedicated-server guard is the client's (not here).
    /// A message the port cannot wrap yet (an achievement tag: `ChatError::Blocked`) is not added; the error is returned.
    pub fn add_new_message(&mut self, env: &WrapEnv, text: &[u16], color: Rgba, width_limit_px: i32) -> Result<(), ChatError> {
        let c = ChatMessageContainer::set_contents(env, text, color, width_limit_px)?;
        self.messages.insert(0, c);
        self.messages.truncate(MAX_MESSAGES);
        Ok(())
    }

    /// `Clear()`.
    pub fn clear(&mut self) {
        self.messages.clear();
    }

    /// Plan 72, 10a.7 item 1: takes the host's chat monitor lines (newest first, the host's `_messages`). When the host's
    /// texts, colours and width limits equal the held lines, the held (wrapped) lines are kept and take the host's timers;
    /// otherwise the list is rebuilt from the host's lines. Returns whether it was rebuilt.
    pub fn sync_host(&mut self, env: &WrapEnv, lines: &[HostLine]) -> Result<bool, ChatError> {
        let same = self.messages.len() == lines.len()
            && self.messages.iter().zip(lines).all(|(m, l)| m.original_text == l.text && m.color == l.color && m.width_limit_px == l.width_limit_px);
        if same {
            for (m, l) in self.messages.iter_mut().zip(lines) {
                m.time_left = l.time_left;
            }
            return Ok(false);
        }
        let mut built = Vec::with_capacity(lines.len().min(MAX_MESSAGES));
        for l in lines.iter().take(MAX_MESSAGES) {
            let mut c = ChatMessageContainer::set_contents(env, &l.text, l.color, l.width_limit_px)?;
            c.time_left = l.time_left;
            built.push(c);
        }
        self.messages = built;
        Ok(true)
    }

    /// `Update()`: when `Main.ChatLineWidthLimit` changed since the last update (the env's width), every container is marked
    /// for a re-wrap (`OnWidthLimitChanged`); then every container updates (its timer, and the wrap when not prepared).
    pub fn update(&mut self, env: &WrapEnv) -> Result<(), ChatError> {
        if self.last_chat_width_limit != env.chat_line_width_limit {
            self.last_chat_width_limit = env.chat_line_width_limit;
            for m in self.messages.iter_mut() {
                m.on_width_limit_changed();
            }
        }
        for m in self.messages.iter_mut() {
            m.update(env)?;
        }
        Ok(())
    }

    /// `Offset(linesOffset)`: the scroll moves by `lines_offset` lines (the caller's wheel or key input), then is clamped.
    pub fn offset(&mut self, lines_offset: i32) {
        self.start_chat_line += lines_offset;
        self.clamp_message_index();
    }

    /// `ClampMessageIndex()` (RemadeChatMonitor.cs 138-175): `_startChatLine` is brought back into the range where the
    /// `show_count` lines fit, counted over the line counts of the containers.
    fn clamp_message_index(&mut self) {
        let count = self.messages.len() as isize;
        let show = self.show_count;
        let mut num: i32 = 0;
        let mut num2: isize = 0;
        let mut num3: i32 = 0;
        let num4 = self.start_chat_line + show;
        while num < num4 && num2 < count {
            let lines = self.messages[num2 as usize].line_count() as i32;
            let num5 = (num4 - num).min(lines);
            num += num5;
            if num < num4 {
                num2 += 1;
                num3 = 0;
            } else {
                num3 = num5;
            }
        }
        let mut num6 = show;
        while num6 > 0 && num > 0 {
            num3 -= 1;
            num6 -= 1;
            num -= 1;
            if num3 < 0 {
                if num2 == 0 {
                    break;
                }
                num2 -= 1;
                num3 = self.messages[num2 as usize].line_count() as i32 - 1;
            }
        }
        self.start_chat_line = num;
    }

    /// `ResetOffset()`: the scroll goes back to the newest line.
    pub fn reset_offset(&mut self) {
        self.start_chat_line = 0;
    }
}

/// `RemadeChatMonitor.DrawChat` (55-110): the row's x and the step between rows (`(88, screenHeight - 30 - 28 - n * 22)`).
pub const ROW_X: f32 = 88.0;
pub const ROW_STEP: i32 = 22;

/// The row position of row `row` (0 is the newest shown line, at the bottom): `(88, screenHeight - 58 - row * 22)`.
pub fn row_position(screen_height: i32, row: i32) -> [f32; 2] {
    [ROW_X, (screen_height - 30 - 28 - row * ROW_STEP) as f32]
}

/// The inputs of one `DrawChat` call (all caller-side: the client's flags and the mouse; see the module doc).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChatDrawIn {
    /// `drawingPlayerChat`: the player chat box is open (then every line is shown, not only the timed ones).
    pub drawing_player_chat: bool,
    /// `Main.screenHeight`.
    pub screen_height: i32,
    /// `Main.mouseTextColor` (pulse), `Main.mouseX`/`mouseY` (`mouse`), `Main.GlobalTimeWrappedHourly` (`glyph_time`).
    pub text: TextInput,
    /// `PlayerInput.IgnoreMouseInterface`.
    pub ignore_mouse_interface: bool,
    /// `Main.mouseLeft`.
    pub mouse_left: bool,
    /// `Main.mouseLeftRelease`.
    pub mouse_left_release: bool,
}

/// The out event of a hovered chat snippet (`snippetWithInversedIndex2[num7].OnHover()`, then `OnClick()` on a click). The
/// snippet is copied out; the caller runs its hover (an item's `Main.HoverItem` and mouse text, `chat_item::item_hover`).
#[derive(Clone, Debug, PartialEq)]
pub struct ChatHoverOut {
    /// The message index (`_messages` order, 0 newest).
    pub message: usize,
    /// The inversed line index (`GetSnippetWithInversedIndex`'s argument).
    pub line: usize,
    /// The snippet index in that line.
    pub snippet_index: usize,
    /// The snippet itself (a copy).
    pub snippet: Snippet,
    /// `OnClick()` runs (`Main.mouseLeft && Main.mouseLeftRelease`). An item snippet has no `OnClick` in vanilla.
    pub click: bool,
}

/// The result of one `DrawChat` call.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatDrawOut {
    /// The number of rows drawn (`num5`).
    pub rows: i32,
    /// The hover out event, only when the mouse interface is not ignored (vanilla skips `OnHover` otherwise).
    pub hover: Option<ChatHoverOut>,
    /// `Main.LocalPlayer.mouseInterface = true`: set when a hover event runs.
    pub claim_mouse_interface: bool,
}

impl ChatMonitor {
    /// `DrawChat(drawingPlayerChat)`: skips the first `start_chat_line` lines, then draws up to `show_count` rows, newest at the
    /// bottom. The loop stops at the first container that is not prepared or cannot be shown (a closed chat shows only the
    /// lines with `time_left > 0`). Each row: the shadow (the four offsets, black, spread 2), then the snippets, then the item
    /// boxes through `item_box` (the caller's glue: `chat_item::draw_item_snippet` for each `Kind::Item`; it is not called for
    /// the shadow pass, as vanilla passes `Color.Black` there). `item_box` gets the snippet and its absolute position.
    pub fn draw<E>(&self, batch: &mut UiBatch, fonts: &TextFonts, input: &ChatDrawIn, item_box: &mut dyn FnMut(&mut UiBatch, &Positioned, [f32; 2]) -> Result<(), E>) -> Result<ChatDrawOut, E>
    where
        E: From<UiError>,
    {
        let len = self.messages.len();
        let mut num = self.start_chat_line;
        let mut num2: usize = 0;
        let mut num3: usize = 0;
        while num > 0 && num2 < len {
            let lines = self.messages[num2].line_count() as i32;
            let num4 = num.min(lines);
            num -= num4;
            num3 += num4 as usize;
            if num3 as i32 == lines {
                num3 = 0;
                num2 += 1;
            }
        }
        let mut out = ChatDrawOut { rows: 0, hover: None, claim_mouse_interface: false };
        let mut hovered: Option<(usize, usize, i32)> = None;
        let mut num5: i32 = 0;
        while num5 < self.show_count && num2 < len {
            let c = &self.messages[num2];
            if !c.prepared || !(input.drawing_player_chat || c.can_be_shown_when_chat_is_closed()) {
                break;
            }
            let line = c.snippet_with_inversed_index(num3);
            let laid = layout(fonts, FontId::MouseText, line, [1.0, 1.0], -1.0);
            let position = row_position(input.screen_height, num5);
            draw_snippets_shadow(batch, fonts, FontId::MouseText, &laid, position, BLACK, 0.0, [0.0, 0.0], [1.0, 1.0], 2.0, &input.text)?;
            let hit = draw_snippets(batch, fonts, FontId::MouseText, &laid, position, 0.0, [0.0, 0.0], [1.0, 1.0], None, &input.text)?;
            for p in laid.iter().filter(|p| matches!(p.snippet.kind, Kind::Item { .. })) {
                let at = [position[0] + p.position[0], position[1] + p.position[1]];
                item_box(batch, p, at)?;
            }
            if hit >= 0 {
                hovered = Some((num2, num3, hit));
            }
            num5 += 1;
            num3 += 1;
            if num3 >= c.line_count() {
                num3 = 0;
                num2 += 1;
            }
        }
        out.rows = num5;
        if let Some((message, line, snippet_index)) = hovered {
            if !input.ignore_mouse_interface {
                let snippet = self.messages[message].snippet_with_inversed_index(line)[snippet_index as usize].clone();
                out.hover = Some(ChatHoverOut {
                    message,
                    line,
                    snippet_index: snippet_index as usize,
                    snippet,
                    click: input.mouse_left && input.mouse_left_release,
                });
                out.claim_mouse_interface = true;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::WHITE;
    use std::collections::HashMap;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// The synthetic mouse-text font of `chat_message`'s tests: every character is 10 px wide, line height 20.
    fn font() -> trs_assets::Font {
        let mut glyphs = HashMap::new();
        for c in " abcdefghijklmnopqrstuvwxyz".chars() {
            glyphs.insert(c, trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0, 10.0, 0.0] });
        }
        trs_assets::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 20, default_char: ' ' }
    }

    fn env(f: &trs_assets::Font, width: i32) -> WrapEnv<'_> {
        WrapEnv { font: f, break_most: false, chat_line_width_limit: width }
    }

    #[test]
    fn the_width_limit_is_the_screen_over_the_ui_scale_less_320() {
        assert_eq!(chat_line_width_limit(1920, 1.0), 1600);
        assert_eq!(chat_line_width_limit(1920, 2.0), 640);
        assert_eq!(chat_line_width_limit(1280, 1.0), 960);
    }

    #[test]
    fn new_messages_go_to_the_front_and_the_list_is_capped_at_500() {
        let f = font();
        let e = env(&f, 1000);
        let mut m = ChatMonitor::new();
        for t in ["one", "two", "three"] {
            m.new_text(&e, &u(t), WHITE).unwrap();
        }
        assert_eq!(m.messages.len(), 3);
        assert_eq!(String::from_utf16_lossy(&m.messages[0].original_text), "three", "newest first");
        assert_eq!(String::from_utf16_lossy(&m.messages[2].original_text), "one");
        for i in 0..(MAX_MESSAGES + 5) {
            m.new_text(&e, &u(&format!("m{}", i % 10)), WHITE).unwrap();
        }
        assert_eq!(m.messages.len(), MAX_MESSAGES, "the cap is 500");
        assert_eq!(m.show_count, SHOW_COUNT);
    }

    #[test]
    fn the_host_lines_are_the_monitor_lines_newest_first_with_the_host_timers() {
        let f = font();
        let e = env(&f, 1000);
        let mut m = ChatMonitor::new();
        let host = vec![
            HostLine { text: u("three"), color: WHITE, width_limit_px: -1, time_left: 590 },
            HostLine { text: u("two"), color: [255, 240, 20, 255], width_limit_px: 300, time_left: 0 },
        ];
        assert!(m.sync_host(&e, &host).unwrap(), "a new list is built");
        assert_eq!(m.messages.len(), 2);
        assert_eq!(String::from_utf16_lossy(&m.messages[0].original_text), "three", "newest first, as the host sends");
        assert_eq!(m.messages[0].time_left, 590, "the host's timer, not the 600 of SetContents");
        assert_eq!(m.messages[1].color, [255, 240, 20, 255]);
        assert_eq!(m.messages[1].width_limit_px, 300);
        assert!(!m.messages[1].can_be_shown_when_chat_is_closed(), "time 0: hidden while the chat is closed");
        assert!(m.messages[0].can_be_shown_when_chat_is_closed());
    }

    #[test]
    fn the_same_host_lines_keep_the_wrapped_lines_and_take_only_the_new_timers() {
        let f = font();
        let e = env(&f, 1000);
        let mut m = ChatMonitor::new();
        let mut host = vec![HostLine { text: u("abc"), color: WHITE, width_limit_px: -1, time_left: 100 }];
        assert!(m.sync_host(&e, &host).unwrap());
        let wrapped = m.messages[0].parsed.clone();
        host[0].time_left = 99;
        assert!(!m.sync_host(&e, &host).unwrap(), "the same texts, colours and widths: kept");
        assert_eq!(m.messages[0].parsed, wrapped);
        assert_eq!(m.messages[0].time_left, 99);
        host.insert(0, HostLine { text: u("new"), color: WHITE, width_limit_px: -1, time_left: 600 });
        assert!(m.sync_host(&e, &host).unwrap(), "a new line rebuilds the list");
        assert_eq!(m.messages.len(), 2);
        assert_eq!(String::from_utf16_lossy(&m.messages[0].original_text), "new", "the newest line is first");
        assert_eq!(String::from_utf16_lossy(&m.messages[1].original_text), "abc");
        assert_eq!(m.messages[1].time_left, 99);
    }

    #[test]
    fn clear_empties_the_list_and_keeps_the_scroll_state() {
        let f = font();
        let e = env(&f, 1000);
        let mut m = ChatMonitor::new();
        m.new_text(&e, &u("x"), WHITE).unwrap();
        m.clear();
        assert!(m.messages.is_empty());
        assert_eq!(m.start_chat_line, 0);
    }

    #[test]
    fn the_scroll_clamps_at_both_ends_for_20_one_line_messages() {
        let f = font();
        let e = env(&f, 1000);
        let mut m = ChatMonitor::new();
        for i in 0..20 {
            m.new_text(&e, &u(&format!("l{}", i)), WHITE).unwrap();
        }
        m.offset(100);
        assert_eq!(m.start_chat_line, 10, "the top is 20 lines minus the 10 shown");
        m.offset(5);
        assert_eq!(m.start_chat_line, 10, "no scroll past the top");
        m.offset(-3);
        assert_eq!(m.start_chat_line, 7);
        m.offset(-100);
        assert_eq!(m.start_chat_line, 0, "no scroll below the newest line");
        m.offset(4);
        m.reset_offset();
        assert_eq!(m.start_chat_line, 0);
    }

    #[test]
    fn the_scroll_counts_lines_not_messages() {
        let f = font();
        let e = env(&f, 1000);
        let mut m = ChatMonitor::new();
        // Each 40-character message is one 400 px line at the wide limit: make them 3 lines with a 30 px limit.
        for _ in 0..4 {
            m.new_text_multiline(&e, &u("aa aa aa aa aa aa"), WHITE, 30).unwrap();
        }
        let total: usize = m.messages.iter().map(|c| c.line_count()).sum();
        assert!(total > 10, "more lines than shown: {}", total);
        m.offset(1000);
        assert_eq!(m.start_chat_line, total as i32 - SHOW_COUNT);
    }

    #[test]
    fn a_width_change_re_wraps_only_the_containers_that_follow_the_chat_width() {
        let f = font();
        let mut m = ChatMonitor::new();
        let wide = env(&f, 1000);
        m.new_text(&wide, &u("aa bb cc"), WHITE).unwrap(); // -1: follows the chat width
        m.new_text_multiline(&wide, &u("aa bb cc"), WHITE, 500).unwrap(); // fixed 500 px
        m.update(&wide).unwrap();
        assert_eq!(m.last_chat_width_limit, 1000);
        assert!(m.messages.iter().all(|c| c.prepared));
        let narrow = env(&f, 25);
        m.update(&narrow).unwrap();
        // messages[0] is the fixed 500 px line (inserted last), messages[1] the chat-width line.
        assert_eq!(m.messages[1].line_count(), 3, "the chat-width line wraps at 25 px");
        assert_eq!(m.messages[0].line_count(), 1, "the fixed 500 px line does not change");
    }
}

#[cfg(test)]
mod draw_tests {
    use super::*;
    use crate::chat::WHITE;
    use crate::mouse_text::test_support::{assets, fonts};
    use trs_render::ui::UiError;
    use trs_render::{Blend, SpriteSampler};

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// A monitor with one plain line "abc" (6 px a character, 16 px lines in the mouse-text fixture) at the wide limit.
    fn one_line(f: &TextFonts, time_left_ticks: i32, prepared: bool) -> ChatMonitor {
        let env = WrapEnv { font: f.font(FontId::MouseText), break_most: false, chat_line_width_limit: 1000 };
        let mut m = ChatMonitor::new();
        m.messages.push(ChatMessageContainer::set_contents(&env, &u("abc"), WHITE, -1).unwrap());
        m.messages[0].time_left = time_left_ticks;
        m.messages[0].prepared = prepared;
        m
    }

    fn input(open: bool, mouse: [f32; 2], ignore: bool) -> ChatDrawIn {
        ChatDrawIn {
            drawing_player_chat: open,
            screen_height: 600,
            text: TextInput { pulse: 255, mouse, glyph_time: 0.0 },
            ignore_mouse_interface: ignore,
            mouse_left: true,
            mouse_left_release: true,
        }
    }

    #[test]
    fn the_rows_sit_at_88_and_screen_height_minus_58_less_22_per_row() {
        assert_eq!(row_position(600, 0), [88.0, 542.0]);
        assert_eq!(row_position(600, 1), [88.0, 520.0]);
        assert_eq!(row_position(1080, 9), [88.0, 1022.0 - 198.0]);
    }

    /// The closed chat: a line is drawn only while its timer is above 0 (no fade). The open chat draws every prepared line.
    #[test]
    fn a_closed_chat_shows_only_lines_with_time_left_and_the_open_chat_shows_all() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let mut none = |_: &mut UiBatch, _: &Positioned, _: [f32; 2]| -> Result<(), UiError> { panic!("no item expected") };
        let shown = one_line(&f, 1, true).draw(&mut batch, &f, &input(false, [0.0, 0.0], false), &mut none).unwrap();
        assert_eq!(shown.rows, 1, "time left 1 is shown");
        let hidden = one_line(&f, 0, true).draw(&mut batch, &f, &input(false, [0.0, 0.0], false), &mut none).unwrap();
        assert_eq!(hidden.rows, 0, "time left 0 is hidden while the chat is closed");
        let open = one_line(&f, 0, true).draw(&mut batch, &f, &input(true, [0.0, 0.0], false), &mut none).unwrap();
        assert_eq!(open.rows, 1, "the open chat shows the line whatever its timer");
        let unprepared = one_line(&f, 600, false).draw(&mut batch, &f, &input(true, [0.0, 0.0], false), &mut none).unwrap();
        assert_eq!(unprepared.rows, 0, "a container that is not prepared stops the loop");
        batch.end().unwrap();
    }

    /// A snippet with `check_for_hover` under the mouse gives the hover out event (not claimed while the interface is ignored).
    #[test]
    fn a_hovered_snippet_gives_the_out_event_and_the_claim_unless_ignored() {
        let mut a = assets();
        let f = fonts(&mut a);
        let mut m = one_line(&f, 600, true);
        m.messages[0].parsed[0][0].check_for_hover = true;
        let mut batch = UiBatch::new();
        batch.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        let mut none = |_: &mut UiBatch, _: &Positioned, _: [f32; 2]| -> Result<(), UiError> { Ok(()) };
        // Row 0 is at y 542; the text is 18 px wide and 16 px high from (88, 542).
        let out = m.draw(&mut batch, &f, &input(true, [90.0, 545.0], false), &mut none).unwrap();
        let h = out.hover.expect("hovered");
        assert_eq!((h.message, h.line, h.snippet_index), (0, 0, 0));
        assert!(h.click && out.claim_mouse_interface);
        assert_eq!(h.snippet.text, u("abc"));
        let ignored = m.draw(&mut batch, &f, &input(true, [90.0, 545.0], true), &mut none).unwrap();
        assert!(ignored.hover.is_none() && !ignored.claim_mouse_interface, "no OnHover while the mouse interface is ignored");
        let away = m.draw(&mut batch, &f, &input(true, [400.0, 100.0], false), &mut none).unwrap();
        assert!(away.hover.is_none() && !away.claim_mouse_interface);
        batch.end().unwrap();
    }
}
