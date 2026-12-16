//! `RemadeChatMonitor` state (GameContent/UI/Chat/RemadeChatMonitor.cs 11-54, 111-181): the message list (cap 500, newest first),
//! `NewText` intake, `Clear`, `Update` (the width re-wrap and the container timers), and the scroll (`Offset`,
//! `ClampMessageIndex`, `ResetOffset`). Compile-only (8e2f); the draw is 8e2g.
//!
//! Client-only UI state (kept by the client, never in the snapshot): `messages`, `start_chat_line`, `show_count`,
//! `last_chat_width_limit`. Caller inputs: the wrap env (the font, the culture's break rule and `Main.ChatLineWidthLimit`,
//! see `chat_line_width_limit`), the message text (already resolved, 8e2 scope decision 8), the colour, and the scroll
//! offset (the Up and Down keys of `DoUpdate_HandleChat`, 8e2j).

use crate::chat::{ChatError, Rgba};
use crate::chat_message::{ChatMessageContainer, WrapEnv};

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
