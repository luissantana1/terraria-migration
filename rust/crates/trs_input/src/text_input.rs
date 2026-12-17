//! `Main.GetInputText` (Main.cs 20212-20319), `Main.PasteTextIn` (20320-20324), `Main.clrInput` (20203-20207) and the
//! char listener of the IME service (Main.cs 10769-10777): plan 71, sub-step 9b2.
//!
//! The state is vanilla's statics, held in one `TextInputState` per process: the keyboard states `inputText` and
//! `oldInputText`, the char buffer (`keyInt`, `keyString`, `keyCount`), `inputTextEnter`, `inputTextEscape`,
//! `imeCompositionActive` and the backspace repeat (`backSpaceRate`, `backSpaceCount`). Text is UTF-16 (`Vec<u16>`), as in
//! C#, so the lengths, the trims and the surrogate rule are vanilla's.
//!
//! Caller duties:
//! - the char listener: `on_key_char` for each char that the platform reports while text input is on (vanilla calls the
//!   listener for every IME char, before `GetInputText` of the same tick);
//! - `get_input_text` where vanilla calls it. `None` is returned where vanilla returns early (`FocusHelper` gates
//!   input off): the flags and the char buffer are then left as they are, and the caller keeps its old text;
//! - the `Clipboard` and `SnippetParser` traits are implemented by the caller (the platform clipboard; the chat tag parser,
//!   `ChatManager.ParseMessage` in trs_ui `chat::parse_message`).
//!
//! The chat machine (8e2j, trs_ui `chat_input`) takes the result as its `get_input_text` closure; `TextEdit` has the same
//! fields as its `TextEdit`.
//!
//! Vanilla difference (announced in the plan's gaps): a char outside the BMP is one buffer entry here and two in vanilla (two
//! UTF-16 halves); the 100-entry limit therefore counts it once.

use crate::xna_gen::Keys;

/// `keyInt` and `keyString` have 100 entries (Main.cs 714-716); the listener drops a char past that (Main.cs 10771).
pub const KEY_BUFFER_LEN: usize = 100;

/// The result of one `GetInputText` call (the same fields as trs_ui `chat_input::TextEdit`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextEdit {
    /// The returned text (UTF-16).
    pub text: Vec<u16>,
    /// `inputTextEnter`: Enter (char 13) was typed in this call.
    pub enter: bool,
    /// `inputTextEscape`: Escape (char 27, or the key on a non-Windows platform) was pressed in this call.
    pub escape: bool,
    /// `imeCompositionActive` after the call (`!string.IsNullOrEmpty(CompositionString)`).
    pub composing: bool,
}

/// `Platform.Get<IClipboard>()`: `Value` (get and set) and `MultiLineValue` (get). The multi-line getter is platform code
/// that is not in the pristine decompile, so the caller supplies it (plan 71 gap 7).
pub trait Clipboard {
    fn value(&self) -> String;
    fn multi_line_value(&self) -> String;
    fn set_value(&mut self, value: &str);
}

/// The chat tag parser's answer for the delete key: `ChatManager.ParseMessage(text, White)` and `array[^1]`.
pub trait SnippetParser {
    /// `Some(n)` when the last snippet of `text` has `DeleteWhole` set, with `n` the length of its `TextOriginal` in
    /// UTF-16 units. `None` when there are no snippets or the last one is not `DeleteWhole`.
    fn delete_whole_units(&self, text: &[u16]) -> Option<usize>;
}

/// The caller's values for one call, read where vanilla reads them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextCall {
    /// `FocusHelper.AllowInputProcessing` (FocusHelper.cs 111).
    pub allow_input_processing: bool,
    /// The `allowMultiLine` argument (chat passes false, the book and sign text boxes may pass true).
    pub allow_multi_line: bool,
    /// `Platform.IsWindows`. Escape is a text-input key only off Windows (Main.cs 20263).
    pub is_windows: bool,
    /// `Keyboard.GetState().GetPressedKeys()` at the end of the call (Main.cs 20297-20299, read after the edit).
    pub device_keys: Vec<Keys>,
    /// `IImeService.CompositionString`. Empty in 1.0 (plan 71 decision D4: no inline composition).
    pub composition_string: String,
}

/// `Main`'s text input statics.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextInputState {
    /// `Main.inputText` (the keys read at the end of the previous call).
    pub input_text: Vec<Keys>,
    /// `Main.oldInputText`.
    pub old_input_text: Vec<Keys>,
    /// `keyString` / `keyInt` entries; `keyCount` is the length (Main.cs 712-716).
    pub key_chars: Vec<char>,
    /// `Main.inputTextEnter`.
    pub input_text_enter: bool,
    /// `Main.inputTextEscape`.
    pub input_text_escape: bool,
    /// `Main.imeCompositionActive`.
    pub ime_composition_active: bool,
    /// `Main.backSpaceRate` (Main.cs 1927; a C# float, so f32 here).
    pub back_space_rate: f32,
    /// `Main.backSpaceCount` (Main.cs 1925).
    pub back_space_count: i32,
}

/// `Utils.IsHighSurrogate` (char range D800-DBFF).
fn is_high_surrogate(unit: u16) -> bool {
    (0xD800..=0xDBFF).contains(&unit)
}

/// `Utils.TrimUserString(s, length)` (Utils.cs 3010-3021), on UTF-16 units: never splits a surrogate pair at the end.
pub fn trim_user_string(s: &[u16], length: usize) -> Vec<u16> {
    if s.len() <= length {
        return s.to_vec();
    }
    let mut length = length;
    if length > 0 && is_high_surrogate(s[length - 1]) {
        length -= 1;
    }
    s[..length].to_vec()
}

/// `Utils.TrimLastCharacter(s)` (Utils.cs 3023-3026).
pub fn trim_last_character(s: &[u16]) -> Vec<u16> {
    trim_user_string(s, s.len().saturating_sub(1))
}

/// `Utils.PressingShift` (Utils.cs 2312-2319): either shift key.
pub fn pressing_shift(keys: &[Keys]) -> bool {
    is_down(keys, Keys::LeftShift) || is_down(keys, Keys::RightShift)
}

/// `Utils.PressingControl` (Utils.cs 2321-2328): either control key.
pub fn pressing_control(keys: &[Keys]) -> bool {
    is_down(keys, Keys::LeftControl) || is_down(keys, Keys::RightControl)
}

/// `Utils.PressingAlt` (Utils.cs 2330-2337): either alt key.
pub fn pressing_alt(keys: &[Keys]) -> bool {
    is_down(keys, Keys::LeftAlt) || is_down(keys, Keys::RightAlt)
}

/// `KeyboardState.IsKeyDown` over a pressed-keys list.
pub fn is_down(keys: &[Keys], key: Keys) -> bool {
    keys.contains(&key)
}

/// `Main.PasteTextIn` (Main.cs 20320-20324): the new keys followed by the clipboard (single or multi-line).
fn paste_text_in(allow_multi_line: bool, clipboard: &dyn Clipboard, new_keys: &[u16]) -> Vec<u16> {
    let clip = if allow_multi_line { clipboard.multi_line_value() } else { clipboard.value() };
    let mut out = new_keys.to_vec();
    out.extend(clip.encode_utf16());
    out
}

fn utf16_to_string(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

impl TextInputState {
    /// The char listener (Main.cs 10769-10777): one entry per char while the buffer has room.
    pub fn on_key_char(&mut self, c: char) {
        if self.key_chars.len() < KEY_BUFFER_LEN {
            self.key_chars.push(c);
        }
    }

    /// `Main.clrInput` (Main.cs 20203-20207).
    pub fn clr_input(&mut self) {
        self.key_chars.clear();
        self.input_text_escape = false;
    }

    /// `Main.GetInputText(oldString, allowMultiLine)` (Main.cs 20212-20319). Returns `None` where vanilla returns
    /// `oldString` unchanged before touching any state (no focus).
    pub fn get_input_text(
        &mut self,
        call: &TextCall,
        old_string: &[u16],
        clipboard: &mut dyn Clipboard,
        parser: &dyn SnippetParser,
    ) -> Option<TextEdit> {
        if !call.allow_input_processing {
            return None;
        }
        self.input_text_enter = false;
        self.input_text_escape = false;
        let mut text: Vec<u16> = old_string.to_vec();
        let mut text2: Vec<u16> = Vec::new();
        let mut flag = false;

        // The keys used by the edit branch are the ones read at the end of the previous call (`inputText` before the
        // swap below); the chars are taken here, so the buffer is empty after the call whichever branch ran (Main.cs 20292).
        let cur = self.input_text.clone();
        let prev = self.old_input_text.clone();
        let chars = std::mem::take(&mut self.key_chars);
        let down = |k: Keys| is_down(&cur, k);
        let was = |k: Keys| is_down(&prev, k);

        if pressing_control(&cur) && !pressing_alt(&cur) {
            if down(Keys::Z) && !was(Keys::Z) {
                text.clear();
            } else if down(Keys::X) && !was(Keys::X) {
                clipboard.set_value(&utf16_to_string(old_string));
                text.clear();
            } else if (down(Keys::C) && !was(Keys::C)) || (down(Keys::Insert) && !was(Keys::Insert)) {
                clipboard.set_value(&utf16_to_string(old_string));
            } else if down(Keys::V) && !was(Keys::V) {
                text2 = paste_text_in(call.allow_multi_line, clipboard, &text2);
            }
        } else {
            if pressing_shift(&cur) {
                if down(Keys::Delete) && !was(Keys::Delete) {
                    clipboard.set_value(&utf16_to_string(old_string));
                    text.clear();
                }
                if down(Keys::Insert) && !was(Keys::Insert) {
                    text2 = paste_text_in(call.allow_multi_line, clipboard, &text2);
                }
            }
            if !call.is_windows && down(Keys::Escape) && !was(Keys::Escape) {
                self.input_text_escape = true;
            }
            for c in chars {
                let num = c as u32;
                if num == 13 {
                    self.input_text_enter = true;
                } else if num == 27 {
                    self.input_text_escape = true;
                } else if num >= 32 && num != 127 {
                    let mut buf = [0u16; 2];
                    text2.extend_from_slice(c.encode_utf16(&mut buf));
                }
            }
        }
        text.extend_from_slice(&text2);
        // `oldInputText = inputText; inputText = Keyboard.GetState();` (Main.cs 20313-20314).
        self.old_input_text = std::mem::replace(&mut self.input_text, call.device_keys.clone());

        // Backspace repeat (Main.cs 20291-20309), on the state just read.
        let back_new = is_down(&self.input_text, Keys::Back);
        let back_old = is_down(&self.old_input_text, Keys::Back);
        if back_new && back_old && !self.ime_composition_active {
            self.back_space_rate -= 0.05;
            if self.back_space_rate < 0.0 {
                self.back_space_rate = 0.0;
            }
            if self.back_space_count <= 0 {
                // `(int)Math.Round(backSpaceRate)`: Math.Round(double) rounds half to even.
                self.back_space_count = (self.back_space_rate as f64).round_ties_even() as i32;
                flag = true;
            }
            self.back_space_count -= 1;
        } else {
            self.back_space_rate = 7.0;
            self.back_space_count = 15;
        }
        if ((back_new && !back_old && !self.ime_composition_active) || flag) && !text.is_empty() {
            // The last chat snippet is removed whole when it is a tag (Main.cs 20311-20312).
            text = match parser.delete_whole_units(&text) {
                Some(units) => text[..text.len().saturating_sub(units)].to_vec(),
                None => trim_last_character(&text),
            };
        }
        self.ime_composition_active = !call.composition_string.is_empty();
        Some(TextEdit {
            text,
            enter: self.input_text_enter,
            escape: self.input_text_escape,
            composing: self.ime_composition_active,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A clipboard that records the sets. `multi` is returned by `multi_line_value`.
    #[derive(Default)]
    struct StubClipboard {
        value: String,
        multi: String,
        sets: RefCell<Vec<String>>,
    }

    impl Clipboard for StubClipboard {
        fn value(&self) -> String {
            self.value.clone()
        }
        fn multi_line_value(&self) -> String {
            self.multi.clone()
        }
        fn set_value(&mut self, value: &str) {
            self.value = value.to_string();
            self.sets.borrow_mut().push(value.to_string());
        }
    }

    /// No tags: every backspace trims one character.
    struct NoTags;
    impl SnippetParser for NoTags {
        fn delete_whole_units(&self, _text: &[u16]) -> Option<usize> {
            None
        }
    }

    /// A tag `[i:5]` (5 units) is removed whole when it ends the text.
    struct ItemTag;
    impl SnippetParser for ItemTag {
        fn delete_whole_units(&self, text: &[u16]) -> Option<usize> {
            let tag: Vec<u16> = "[i:5]".encode_utf16().collect();
            if text.ends_with(&tag) { Some(tag.len()) } else { None }
        }
    }

    fn u16s(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// One call: the chars of this tick go to the listener first, then `GetInputText` with the device keys of this call.
    fn call(st: &mut TextInputState, clip: &mut StubClipboard, old: &str, keys: &[Keys], chars: &str) -> String {
        for c in chars.chars() {
            st.on_key_char(c);
        }
        let call = TextCall {
            allow_input_processing: true,
            allow_multi_line: false,
            is_windows: false,
            device_keys: keys.to_vec(),
            composition_string: String::new(),
        };
        let edit = st.get_input_text(&call, &u16s(old), clip, &NoTags).expect("focused");
        String::from_utf16(&edit.text).expect("valid")
    }

    /// The script: 28 calls and about 40 key and char events. Each call reads the keys held at its end; a key edge is
    /// processed one call later (`inputText` is read at the end of the call, `oldInputText` before it), except Back,
    /// which is read and processed in the same call (Main.cs 20291 after 20313).
    #[test]
    fn script_typing_paste_undo_clear_and_multibyte() {
        let mut st = TextInputState::default();
        let mut clip = StubClipboard::default();
        let mut t = String::new();
        let mut step = |st: &mut TextInputState, clip: &mut StubClipboard, keys: &[Keys], chars: &str, expect: &str| {
            t = call(st, clip, &t.clone(), keys, chars);
            assert_eq!(t, expect);
        };
        // 1-2: typing; the chars are in the text in the call they arrive (no key edge needed).
        step(&mut st, &mut clip, &[], "Hi", "Hi");
        step(&mut st, &mut clip, &[], "\u{e9}", "Hi\u{e9}");
        // 3: a multi-byte char (U+4E2D, one UTF-16 unit).
        step(&mut st, &mut clip, &[], "\u{4e2d}", "Hi\u{e9}\u{4e2d}");
        // 4-5: Back is read and removes one char in the same call (`back_new && !back_old`).
        step(&mut st, &mut clip, &[Keys::Back], "", "Hi\u{e9}");
        step(&mut st, &mut clip, &[], "", "Hi\u{e9}");
        // 6: a char.
        step(&mut st, &mut clip, &[], "!", "Hi\u{e9}!");
        // 7-10: Shift+Delete cuts the whole text into the clipboard (set in call 9, the edge of call 8's keys).
        step(&mut st, &mut clip, &[Keys::LeftShift], "", "Hi\u{e9}!");
        step(&mut st, &mut clip, &[Keys::LeftShift, Keys::Delete], "", "Hi\u{e9}!");
        step(&mut st, &mut clip, &[Keys::LeftShift, Keys::Delete], "", "");
        assert_eq!(clip.value, "Hi\u{e9}!");
        step(&mut st, &mut clip, &[], "", "");
        // 11: three chars.
        step(&mut st, &mut clip, &[], "abc", "abc");
        // 12-14: Ctrl then Ctrl+V; the paste is the clipboard value, appended.
        step(&mut st, &mut clip, &[Keys::LeftControl], "", "abc");
        step(&mut st, &mut clip, &[Keys::LeftControl, Keys::V], "", "abc");
        step(&mut st, &mut clip, &[Keys::LeftControl, Keys::V], "", "abcHi\u{e9}!");
        // 15: V still held, no new edge.
        step(&mut st, &mut clip, &[Keys::LeftControl], "", "abcHi\u{e9}!");
        // 16-18: Ctrl+X copies the old text and empties the box.
        step(&mut st, &mut clip, &[Keys::LeftControl, Keys::X], "", "abcHi\u{e9}!");
        step(&mut st, &mut clip, &[Keys::LeftControl, Keys::X], "", "");
        assert_eq!(clip.value, "abcHi\u{e9}!");
        step(&mut st, &mut clip, &[Keys::LeftControl], "", "");
        step(&mut st, &mut clip, &[], "", "");
        // 20: two chars.
        step(&mut st, &mut clip, &[], "ok", "ok");
        // 21-22: Ctrl+Z clears (the undo of this box).
        step(&mut st, &mut clip, &[Keys::LeftControl, Keys::Z], "", "ok");
        step(&mut st, &mut clip, &[Keys::LeftControl, Keys::Z], "", "");
        step(&mut st, &mut clip, &[], "", "");
        // 24-25: Enter (char 13) sets the flag and adds nothing.
        step(&mut st, &mut clip, &[], "a", "a");
        let enter = call_edit(&mut st, &mut clip, "a", "\r");
        assert_eq!(enter, (String::from("a"), true, false));
        // 26: the controls 8, 9 and 127 are not typed (Main.cs 20283).
        step(&mut st, &mut clip, &[], "\u{8}\t\u{7f}", "a");
        assert!(!st.input_text_enter);
        // 27: Escape (char 27) sets the escape flag.
        let esc = call_edit(&mut st, &mut clip, "a", "\u{1b}");
        assert_eq!(esc, (String::from("a"), false, true));
        // 28: Back removes the last char.
        step(&mut st, &mut clip, &[Keys::Back], "", "");
    }

    /// One call returning the edit (text, enter, escape).
    fn call_edit(st: &mut TextInputState, clip: &mut StubClipboard, old: &str, chars: &str) -> (String, bool, bool) {
        for c in chars.chars() {
            st.on_key_char(c);
        }
        let c = TextCall { allow_input_processing: true, ..TextCall::default() };
        let e = st.get_input_text(&c, &u16s(old), clip, &NoTags).expect("focused");
        (String::from_utf16(&e.text).expect("valid"), e.enter, e.escape)
    }

    /// Held Back: the repeat fires on the calls the C# arithmetic gives (see the comments). Start rate 7, count 15.
    /// Call 1: edge, deletes (rate 7, count 15). Calls 2-16 held: count 14..0, rate 6.95..6.20. Call 17: count 0, rate
    /// 6.15 rounds to 6, count 5, flag, delete. Calls 18-22: count 4..0. Call 23: rate 5.9 rounds to 6, delete.
    /// Calls 24-28 count 4..0; call 29: rate 5.6 rounds to 6, delete. Deletions: calls 1, 17, 23, 29 (4 chars).
    #[test]
    fn held_back_repeats_on_the_c_timeline() {
        let mut st = TextInputState::default();
        let mut clip = StubClipboard::default();
        let mut t = "abcdefghijklmnopqrstuvwxyz0123456789".to_string();
        let mut deletes_at = Vec::new();
        for n in 1..=29 {
            let before = t.len();
            t = call(&mut st, &mut clip, &t.clone(), &[Keys::Back], "");
            if t.len() < before {
                deletes_at.push(n);
            }
        }
        assert_eq!(deletes_at, vec![1, 17, 23, 29]);
        assert_eq!(t.len(), 36 - 4);
    }

    #[test]
    fn tag_is_removed_whole_by_backspace() {
        let mut st = TextInputState::default();
        let mut clip = StubClipboard::default();
        let c = TextCall { allow_input_processing: true, device_keys: vec![Keys::Back], ..TextCall::default() };
        let e = st.get_input_text(&c, &u16s("ab[i:5]"), &mut clip, &ItemTag).expect("focused");
        assert_eq!(String::from_utf16(&e.text).unwrap(), "ab");
    }

    #[test]
    fn no_focus_leaves_state_and_buffer_alone() {
        let mut st = TextInputState::default();
        let mut clip = StubClipboard::default();
        st.on_key_char('x');
        st.input_text_enter = true;
        let c = TextCall { allow_input_processing: false, ..TextCall::default() };
        assert!(st.get_input_text(&c, &u16s("q"), &mut clip, &NoTags).is_none());
        assert_eq!(st.key_chars, vec!['x']);
        assert!(st.input_text_enter);
    }

    #[test]
    fn buffer_keeps_the_first_hundred_chars() {
        let mut st = TextInputState::default();
        for _ in 0..105 {
            st.on_key_char('z');
        }
        assert_eq!(st.key_chars.len(), KEY_BUFFER_LEN);
        let mut clip = StubClipboard::default();
        let t = call(&mut st, &mut clip, "", &[], "");
        assert_eq!(t.len(), 100);
        assert!(st.key_chars.is_empty());
    }

    #[test]
    fn trim_does_not_split_a_surrogate_pair() {
        // "a" then U+1F600 (D83D DE00): trimming the last char would leave a lone high surrogate, so one more unit goes.
        let s = u16s("a\u{1F600}");
        assert_eq!(trim_last_character(&s), u16s("a"));
        assert_eq!(trim_user_string(&s, 2), u16s("a"));
        assert_eq!(trim_last_character(&u16s("ab")), u16s("a"));
    }

    #[test]
    fn paste_multi_line_uses_the_multi_line_value() {
        let mut st = TextInputState::default();
        let mut clip = StubClipboard { value: "one".into(), multi: "one\ntwo".into(), ..Default::default() };
        // Ctrl held, V edge (call 1 reads it, call 2 processes it).
        st.input_text = vec![Keys::LeftControl];
        let c = |keys: Vec<Keys>, multi: bool| TextCall { allow_input_processing: true, allow_multi_line: multi, device_keys: keys, ..TextCall::default() };
        st.get_input_text(&c(vec![Keys::LeftControl, Keys::V], true), &[], &mut clip, &NoTags);
        let e = st.get_input_text(&c(vec![Keys::LeftControl, Keys::V], true), &[], &mut clip, &NoTags).expect("focused");
        assert_eq!(String::from_utf16(&e.text).unwrap(), "one\ntwo");
    }
}
