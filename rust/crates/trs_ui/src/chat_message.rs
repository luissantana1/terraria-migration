//! The chat line containers (plan 70, 8e2e): vanilla's `ChatMessageContainer` (UI/Chat/ChatMessageContainer.cs 1-78), `ChatLine`
//! (UI/Chat/ChatLine.cs 1-45) and `ChatColors` (Chat/ChatColors.cs 1-20), as state structs and pure functions.
//!
//! Vanilla's wrap is `Utils.WordwrapStringSmart(text, colour, MouseText font, width, 10)` (Utils.cs 854-873): `ChatManager.ParseMessage`,
//! then `ChatManager.LayoutSnippets(font, snippets, 1, width)`, grouped by line, at most 10 lines (a line past the tenth is dropped).
//!
//! The "fade" of the 600-tick timer is NOT an alpha: vanilla has no alpha in the chat draw (`RemadeChatMonitor.DrawChat` draws
//! the snippets in their colours). The timer is a visibility rule: `CanBeShownWhenChatIsClosed` is `_timeLeft > 0`, so a line is
//! drawn while the chat is closed until the tick count reaches 600. [`ChatMessageContainer::can_be_shown_when_chat_is_closed`]
//! is that rule. Compile and unit tests only (VALIDATION_RULES item 1).
//!
//! Client values (UI only, no snapshot): the container's `original_text`, `color`, `width_limit_px` (-1 is `Main.ChatLineWidthLimit`),
//! `time_left` and `prepared`; the chat width (`Main.ChatLineWidthLimit`, a caller input here, see [`WrapEnv`]); the font and the
//! culture's `BreaksBetweenMostGlyphs` (`break_most`, inputs). None of them is in the snapshot.

use trs_assets::Font;

use crate::chat::{layout_snippets, parse_message, ChatError, Rgba, Snippet};

/// `_timeLeft = 600` (SetContents): the ticks a line stays visible while the chat is closed.
pub const TIME_LEFT_TICKS: i32 = 600;
/// `Utils.WordwrapStringSmart(..., 10)`: the most lines of one message.
pub const MAX_LINES: usize = 10;

/// What a wrap needs from outside: the font, the culture's break rule, and `Main.ChatLineWidthLimit` (used when a container's
/// own width is -1).
#[derive(Clone, Copy)]
pub struct WrapEnv<'a> {
    pub font: &'a Font,
    pub break_most: bool,
    pub chat_line_width_limit: i32,
}

/// `Utils.WordwrapStringSmart(text, c, font, maxWidth, maxLines)`: the snippets of each line, at most `max_lines` lines.
pub fn wordwrap_smart(env: &WrapEnv, text: &[u16], colour: Rgba, max_width: f32, max_lines: usize) -> Result<Vec<Vec<Snippet>>, ChatError> {
    let snippets = parse_message(text, colour)?;
    let positioned = layout_snippets(env.font, &snippets, [1.0, 1.0], max_width, env.break_most);
    let mut lines: Vec<Vec<Snippet>> = vec![Vec::new()];
    for item in positioned {
        while item.line >= lines.len() {
            if lines.len() == max_lines {
                return Ok(lines);
            }
            lines.push(Vec::new());
        }
        lines[item.line].push(item.snippet);
    }
    Ok(lines)
}

/// `ChatMessageContainer`: one message, its wrapped lines, and its timer.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatMessageContainer {
    /// `OriginalText` (the text as sent: the caller's resolved string, decision 8 of the 8e2 scope).
    pub original_text: Vec<u16>,
    /// `_prepared`: the lines are current for the width they were wrapped at.
    pub prepared: bool,
    /// `_parsedText`: the wrapped lines, in order (index 0 is the first line).
    pub parsed: Vec<Vec<Snippet>>,
    /// `_color`: the base colour of the message.
    pub color: Rgba,
    /// `_widthLimitInPixels`: -1 means `Main.ChatLineWidthLimit` at the wrap.
    pub width_limit_px: i32,
    /// `_timeLeft`: 600 at the start, down by one per `Update`, not below 0.
    pub time_left: i32,
}

impl ChatMessageContainer {
    /// `SetContents(text, color, widthLimitInPixels)`: the timer restarts at 600 and the message is wrapped now.
    pub fn set_contents(env: &WrapEnv, text: &[u16], color: Rgba, width_limit_px: i32) -> Result<Self, ChatError> {
        let mut c = ChatMessageContainer { original_text: text.to_vec(), prepared: false, parsed: Vec::new(), color, width_limit_px, time_left: TIME_LEFT_TICKS };
        c.refresh(env)?;
        Ok(c)
    }

    /// `LineCount` (`_parsedText.Count`).
    pub fn line_count(&self) -> usize {
        self.parsed.len()
    }

    /// `CanBeShownWhenChatIsClosed` (`_timeLeft > 0`): the visibility rule of the closed chat.
    pub fn can_be_shown_when_chat_is_closed(&self) -> bool {
        self.time_left > 0
    }

    /// `OnWidthLimitChanged`: a container that follows the chat width (-1) is wrapped again at the next refresh.
    pub fn on_width_limit_changed(&mut self) {
        if self.width_limit_px == -1 {
            self.prepared = false;
        }
    }

    /// `Update()`: the timer goes down by one (not below 0), then the refresh runs (it wraps only when not prepared).
    pub fn update(&mut self, env: &WrapEnv) -> Result<(), ChatError> {
        if self.time_left > 0 {
            self.time_left -= 1;
        }
        self.refresh(env)
    }

    /// `GetSnippetWithInversedIndex(snippetIndex)`: the line at `count - 1 - snippet_index` (the monitor counts from the newest line).
    pub fn snippet_with_inversed_index(&self, snippet_index: usize) -> &[Snippet] {
        &self.parsed[self.parsed.len() - 1 - snippet_index]
    }

    /// `Refresh()`: when not prepared, wrap at the container's width (or the chat width for -1) to at most 10 lines.
    fn refresh(&mut self, env: &WrapEnv) -> Result<(), ChatError> {
        if self.prepared {
            return Ok(());
        }
        self.prepared = true;
        let num = if self.width_limit_px == -1 { env.chat_line_width_limit } else { self.width_limit_px };
        self.parsed = wordwrap_smart(env, &self.original_text, self.color, num as f32, MAX_LINES)?;
        Ok(())
    }
}

/// `ChatLine` (the legacy line type, used by the legacy monitor only, which this build does not use: 8e2h).
#[derive(Clone, Debug, PartialEq)]
pub struct ChatLine {
    /// `color = Color.White`.
    pub color: Rgba,
    /// `showTime`: down by one per `UpdateTimeLeft`, not below 0.
    pub show_time: i32,
    /// `originalText = ""`.
    pub original_text: Vec<u16>,
    /// `parsedText` (empty by default).
    pub parsed_text: Vec<Snippet>,
    /// `parsingPixelLimit` (null by default).
    pub parsing_pixel_limit: Option<i32>,
    /// `needsParsing` (false by default).
    pub needs_parsing: bool,
}

impl Default for ChatLine {
    fn default() -> Self {
        ChatLine {
            color: [255, 255, 255, 255],
            show_time: 0,
            original_text: Vec::new(),
            parsed_text: Vec::new(),
            parsing_pixel_limit: None,
            needs_parsing: false,
        }
    }
}

impl ChatLine {
    /// `UpdateTimeLeft()`: `showTime` down by one (not below 0); `needsParsing` is cleared.
    pub fn update_time_left(&mut self) {
        if self.show_time > 0 {
            self.show_time -= 1;
        }
        self.needs_parsing = false;
    }

    /// `Copy(other)`: every field is taken from `other`.
    pub fn copy_from(&mut self, other: &ChatLine) {
        *self = other.clone();
    }

    /// `FlagAsNeedsReprocessing()`.
    pub fn flag_as_needs_reprocessing(&mut self) {
        self.needs_parsing = true;
    }
}

/// `ChatColors` (Chat/ChatColors.cs): the colours of the server and game messages (alpha 255).
pub const BOSS_OR_EVENT: Rgba = [175, 75, 255, 255];
pub const WORLD: Rgba = [50, 255, 130, 255];
pub const NPC_TRAVEL: Rgba = [50, 125, 255, 255];
pub const SERVER_MESSAGE: Rgba = [255, 240, 20, 255];
pub const DEATH: Rgba = [255, 25, 25, 255];
pub const COMMAND: Rgba = [250, 250, 0, 255];
pub const ERROR: Rgba = [250, 0, 0, 255];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::WHITE;
    use std::collections::HashMap;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// A synthetic mouse-text font: every character is 10 pixels wide (a space too), with no spacing and a line height of 20.
    /// The wrap points are then those of the layout rule on whole-character widths (the real font is the probe's, 8b4).
    fn font() -> Font {
        let mut glyphs = HashMap::new();
        for c in " abcdefghijklmnopqrstuvwxyz".chars() {
            glyphs.insert(c, trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0, 10.0, 0.0] });
        }
        Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 20, default_char: ' ' }
    }

    fn env(f: &Font) -> WrapEnv<'_> {
        WrapEnv { font: f, break_most: false, chat_line_width_limit: 1000 }
    }

    fn text_of(line: &[Snippet]) -> String {
        line.iter().map(|s| String::from_utf16_lossy(&s.text)).collect()
    }

    #[test]
    fn a_short_message_is_one_line_and_a_narrow_one_wraps_at_a_space() {
        let f = font();
        let e = env(&f);
        let one = ChatMessageContainer::set_contents(&e, &u("aa bb"), WHITE, 500).unwrap();
        assert_eq!(one.line_count(), 1, "50 px fits 500");
        // 5 characters of 10 px: the 25 px limit holds "aa" (20 px), so the break is at the space before "bb".
        let two = ChatMessageContainer::set_contents(&e, &u("aa bb"), WHITE, 25).unwrap();
        assert_eq!(two.line_count(), 2);
        assert!(text_of(&two.parsed[1]).starts_with("bb"), "second line {:?}", text_of(&two.parsed[1]));
    }

    #[test]
    fn the_monitor_index_counts_from_the_newest_line() {
        let f = font();
        let e = env(&f);
        let c = ChatMessageContainer::set_contents(&e, &u("aa bb"), WHITE, 25).unwrap();
        assert_eq!(text_of(c.snippet_with_inversed_index(0)), text_of(&c.parsed[1]));
        assert_eq!(text_of(c.snippet_with_inversed_index(1)), text_of(&c.parsed[0]));
    }

    #[test]
    fn a_message_is_at_most_ten_lines() {
        let f = font();
        let e = env(&f);
        // "a " forty times at 15 px: one letter per line, so there are 40 lines before the cap.
        let long = "a ".repeat(40);
        let c = ChatMessageContainer::set_contents(&e, &u(&long), WHITE, 15).unwrap();
        assert_eq!(c.line_count(), MAX_LINES, "lines past the tenth are dropped");
    }

    #[test]
    fn the_timer_starts_at_600_and_the_closed_chat_shows_a_line_until_it_reaches_zero() {
        let f = font();
        let e = env(&f);
        let mut c = ChatMessageContainer::set_contents(&e, &u("aa"), WHITE, 500).unwrap();
        assert_eq!(c.time_left, 600);
        assert!(c.can_be_shown_when_chat_is_closed(), "tick 0");
        for _ in 0..300 {
            c.update(&e).unwrap();
        }
        assert_eq!(c.time_left, 300);
        assert!(c.can_be_shown_when_chat_is_closed(), "tick 300");
        for _ in 0..299 {
            c.update(&e).unwrap();
        }
        assert_eq!(c.time_left, 1);
        assert!(c.can_be_shown_when_chat_is_closed(), "tick 599");
        c.update(&e).unwrap();
        assert_eq!(c.time_left, 0);
        assert!(!c.can_be_shown_when_chat_is_closed(), "tick 600 is hidden");
        c.update(&e).unwrap();
        assert_eq!(c.time_left, 0, "the timer does not go below 0");
    }

    #[test]
    fn a_container_on_the_chat_width_is_wrapped_again_only_after_a_width_change() {
        let f = font();
        let mut narrow = WrapEnv { font: &f, break_most: false, chat_line_width_limit: 25 };
        let mut c = ChatMessageContainer::set_contents(&narrow, &u("aa bb"), WHITE, -1).unwrap();
        assert_eq!(c.line_count(), 2, "wrapped at the chat width 25");
        narrow.chat_line_width_limit = 500;
        c.update(&narrow).unwrap();
        assert_eq!(c.line_count(), 2, "no refresh while prepared");
        c.on_width_limit_changed();
        assert!(!c.prepared);
        c.update(&narrow).unwrap();
        assert_eq!(c.line_count(), 1, "re-wrapped at the new chat width");
    }

    #[test]
    fn a_fixed_width_container_ignores_the_chat_width_change() {
        let f = font();
        let e = env(&f);
        let mut c = ChatMessageContainer::set_contents(&e, &u("aa bb"), WHITE, 25).unwrap();
        c.on_width_limit_changed();
        assert!(c.prepared, "only a -1 container is marked");
    }

    #[test]
    fn an_item_tag_with_a_negative_id_stops_the_container() {
        let f = font();
        let e = env(&f);
        assert!(matches!(ChatMessageContainer::set_contents(&e, &u("[i:-1]"), WHITE, 500), Err(ChatError::Blocked(_))));
        // An achievement tag is a snippet now (AchievementTagHandler): an unknown name is plain text.
        assert!(ChatMessageContainer::set_contents(&e, &u("[a:Some]"), WHITE, 500).is_ok());
    }

    #[test]
    fn chat_line_timer_and_copy() {
        let mut a = ChatLine { show_time: 2, needs_parsing: true, ..ChatLine::default() };
        a.update_time_left();
        assert_eq!((a.show_time, a.needs_parsing), (1, false));
        a.update_time_left();
        a.update_time_left();
        assert_eq!(a.show_time, 0, "not below 0");
        let mut b = ChatLine::default();
        b.original_text = u("hi");
        b.flag_as_needs_reprocessing();
        assert!(b.needs_parsing);
        a.copy_from(&b);
        assert_eq!(a, b);
        assert_eq!(ChatLine::default().color, WHITE);
    }

    #[test]
    fn chat_colours_are_the_seven_named_ones() {
        assert_eq!(BOSS_OR_EVENT, [175, 75, 255, 255]);
        assert_eq!(WORLD, [50, 255, 130, 255]);
        assert_eq!(NPC_TRAVEL, [50, 125, 255, 255]);
        assert_eq!(SERVER_MESSAGE, [255, 240, 20, 255]);
        assert_eq!(DEATH, [255, 25, 25, 255]);
        assert_eq!(COMMAND, [250, 250, 0, 255]);
        assert_eq!(ERROR, [250, 0, 0, 255]);
    }
}
