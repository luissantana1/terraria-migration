//! Vanilla's word wrap and string measure on top of `trs_assets::Font` (plan 70, 8b4 slice 2): ReLogic's `WrappedTextBuilder`,
//! `StringReader.ReadUntilBreakable` and `StringReaderWrapExtension` (the line break rules), `DynamicSpriteFont.CreateWrappedText`
//! (both overloads), and `Utils.WordwrapString`. Text is handled as UTF-16 code units, as C# handles a string, so a break or a
//! hard break never splits a code unit that vanilla would keep whole. The rules are ported line by line from the decompiled
//! ReLogic.dll (`terraria-reference/decompiled-pristine`); the probe's wrap lines (`UiLayoutProbe.cs`, `UI_TEXT_SPEC`) are the
//! reference (`tests/text_wrap.rs`).
//!
//! The culture is an input: `BreaksBetweenMostGlyphs(culture)` is true for the two Chinese cultures, by their LCID (vanilla
//! compares with `zh-Hans` and `zh-Hant`). The Language module (8b5) gives the active culture; the probe reads it from the
//! localisation set to English.

use trs_assets::Font;

/// The LCID of `zh-Hans` and of `zh-Hant` on the probe's runtime (`[ui-text] lcid` line).
pub const LCID_ZH_HANS: i32 = 4;
pub const LCID_ZH_HANT: i32 = 31748;

/// `StringReaderWrapExtension.BreaksBetweenMostGlyphs(culture)`, by the culture's LCID.
pub fn breaks_between_most_glyphs(lcid: i32) -> bool {
    if lcid != LCID_ZH_HANS {
        return lcid == LCID_ZH_HANT;
    }
    true
}

/// `StringReaderWrapExtension.InvalidCharactersForLineStart` (ReLogic), as written there.
const INVALID_LINE_START: &str = "!%),.:;?]}¢°·'\"†‡›℃∶、。〃〆〕〗〞﹚﹜！＂％＇），．：；？！］｝～ \n!),.:;?]}¢·–— '\"• 、。〆〞〕〉》」︰︱︲︳﹐﹑﹒﹓﹔﹕﹖﹘﹚﹜！），．：；？︶︸︺︼︾﹀﹂﹗］｜｝､";
/// `StringReaderWrapExtension.InvalidCharactersForLineEnd`.
const INVALID_LINE_END: &str = "$(£¥·'\"〈《「『【〔〖〝﹙﹛＄（．［｛￡￥([{£¥'\"‵〈《「『〔〝︴﹙﹛（｛︵︷︹︻︽︿﹁﹃﹏";
/// `StringReaderWrapExtension.WordTerminators`.
const WORD_TERMINATORS: &str = "！，。、：？";
/// `StringReaderWrapExtension.Numeric`.
const NUMERIC: &str = "0123456789,.";

/// A set of UTF-16 units written as the decompiled `CharacterSet` (a bool per unit): membership by the unit.
fn in_set(set: &str, unit: u16) -> bool {
    set.encode_utf16().any(|u| u == unit)
}

/// `StringReaderWrapExtension.IsIgnoredCharacter`: a control character other than the newline.
fn is_ignored(unit: u16) -> bool {
    if unit < 0x20 {
        return unit != 0x0A;
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Space,
    NewLine,
    Word,
    None,
}

/// `StringReaderWrapExtension.GetModeForCharacter`.
fn mode_for(unit: u16) -> Mode {
    if is_ignored(unit) {
        return Mode::None;
    }
    match unit {
        0x0A => Mode::NewLine,
        0x20 | 0x2009 | 0x200A | 0x200B => Mode::Space,
        _ => Mode::Word,
    }
}

/// `StringReaderWrapExtension.CanBreakBetween(previous, next, culture)`.
fn can_break_between(previous: u16, next: u16, break_most: bool) -> bool {
    if break_most {
        if in_set(NUMERIC, previous) && in_set(NUMERIC, next) {
            return false;
        }
        if !in_set(INVALID_LINE_END, previous) {
            return !in_set(INVALID_LINE_START, next);
        }
        return false;
    }
    in_set(WORD_TERMINATORS, previous)
}

/// `StringReader.ReadUntilBreakable(culture)` over `text` from `*pos`: the next token that does not break inside. `pos` moves
/// past it. The reader stops at a NUL unit, as `Peek() > 0` does in C#.
fn read_until_breakable(text: &[u16], pos: &mut usize, break_most: bool) -> Vec<u16> {
    let mut sb: Vec<u16> = Vec::new();
    let mut c = text[*pos];
    let mut mode = Mode::None;
    while *pos < text.len() && text[*pos] != 0 {
        if is_ignored(text[*pos]) {
            *pos += 1;
            continue;
        }
        let previous = c;
        c = text[*pos];
        let mode2 = mode;
        mode = mode_for(c);
        if !sb.is_empty() && mode2 != mode {
            return sb;
        }
        if sb.is_empty() {
            sb.push(text[*pos]);
            *pos += 1;
            continue;
        }
        if can_break_between(previous, c, break_most) {
            return sb;
        }
        sb.push(text[*pos]);
        *pos += 1;
    }
    sb
}

/// `GlyphMetrics.KernedWidth`: left padding + character width + right padding.
fn kerned_width(k: [f32; 3]) -> f32 {
    k[0] + k[1] + k[2]
}

/// `GlyphMetrics.KernedWidthOnNewLine`: the left padding is not negative on a new line.
fn kerned_width_on_new_line(k: [f32; 3]) -> f32 {
    k[0].max(0.0) + k[1] + k[2]
}

/// `WrappedTextBuilder.NonBreakingText`: a token with its width and its width when it starts a line.
struct NonBreaking {
    text: Vec<u16>,
    width: f32,
    width_on_new_line: f32,
    is_whitespace: bool,
}

impl NonBreaking {
    fn new(font: &Font, text: Vec<u16>) -> Self {
        let mut is_whitespace = true;
        let mut num = 0.0f32;
        let mut num2 = 0.0f32;
        for (i, &u) in text.iter().enumerate() {
            let k = font.kerning_unit(u);
            if i == 0 {
                num2 = kerned_width_on_new_line(k) - kerned_width(k);
            } else {
                num += font.spacing;
            }
            num += kerned_width(k);
            if u != b' ' as u16 {
                is_whitespace = false;
            }
        }
        NonBreaking { text, width: num, width_on_new_line: num + num2, is_whitespace }
    }
}

/// `WrappedTextBuilder`: the completed text and the working line, as C# builds them.
struct Builder<'a> {
    font: &'a Font,
    break_most: bool,
    max_width: f32,
    completed: Vec<u16>,
    working: Vec<u16>,
    working_width: f32,
    first_line: bool,
}

impl<'a> Builder<'a> {
    fn new(font: &'a Font, break_most: bool, max_width: f32, first_line_offset: f32) -> Self {
        Builder {
            font,
            break_most,
            max_width,
            completed: Vec::new(),
            working: Vec::new(),
            working_width: first_line_offset,
            first_line: true,
        }
    }

    fn commit_working_line(&mut self) {
        if !self.first_line {
            self.completed.push(0x0A);
        }
        self.working_width = 0.0;
        self.completed.extend_from_slice(&self.working);
        self.working.clear();
        self.first_line = false;
    }

    fn finish_partial_line(&mut self) {
        if self.working_width > 0.0 {
            self.commit_working_line();
        }
    }

    fn append(&mut self, token: NonBreaking) {
        let num = if self.working_width != 0.0 {
            self.working_width + self.font.spacing + token.width
        } else {
            token.width_on_new_line
        };
        if num <= self.max_width {
            self.working.extend_from_slice(&token.text);
            self.working_width = num;
            return;
        }
        self.finish_partial_line();
        if !token.is_whitespace {
            if token.width_on_new_line <= self.max_width {
                self.working.extend_from_slice(&token.text);
                self.working_width = token.width_on_new_line;
            } else {
                self.append_with_hard_breaks(&token.text);
            }
        }
    }

    /// `AppendWithHardBreaks`: the C# loop's index moves back by one for each unit taken off the working line and for the
    /// hyphen's own repeat, so the index is signed here.
    fn append_with_hard_breaks(&mut self, text: &[u16]) {
        let mut i: isize = 0;
        while i < text.len() as isize {
            let c = text[i as usize];
            let k = self.font.kerning_unit(c);
            let num = if !self.working.is_empty() {
                self.working_width + self.font.spacing + kerned_width(k)
            } else {
                kerned_width_on_new_line(k)
            };
            if num <= self.max_width {
                self.working.push(c);
                self.working_width = num;
            } else if self.working.len() > 1 && !self.break_most {
                self.working_width += self.font.spacing + kerned_width(self.font.kerning_unit(b'-' as u16));
                while self.working.len() > 1 && self.working_width > self.max_width {
                    let last = *self.working.last().unwrap();
                    self.working_width -= self.font.spacing + kerned_width(self.font.kerning_unit(last));
                    self.working.pop();
                    i -= 1;
                }
                self.working.push(b'-' as u16);
                self.finish_partial_line();
                i -= 1;
            } else {
                self.finish_partial_line();
                self.working.push(c);
                self.working_width = kerned_width_on_new_line(k);
            }
            i += 1;
        }
    }

    /// `WrappedTextBuilder.Build`: newlines commit the line; the other text goes token by token.
    fn build(mut self, text: &[u16]) -> Vec<u16> {
        let mut pos = 0usize;
        while pos < text.len() && text[pos] != 0 {
            if text[pos] == 0x0A {
                pos += 1;
                self.commit_working_line();
            } else {
                let token = read_until_breakable(text, &mut pos, self.break_most);
                let token = NonBreaking::new(self.font, token);
                self.append(token);
            }
        }
        self.commit_working_line();
        self.completed
    }
}

/// `DynamicSpriteFont.CreateWrappedText(text, maxWidth, firstLineOffset, culture)`: `text` unchanged when `maxWidth` is 0 or
/// less.
pub fn create_wrapped_text(font: &Font, text: &[u16], max_width: f32, first_line_offset: f32, break_most: bool) -> Vec<u16> {
    if max_width <= 0.0 {
        return text.to_vec();
    }
    Builder::new(font, break_most, max_width, first_line_offset).build(text)
}

/// `DynamicSpriteFont.CreateWrappedText(text, scale, maxWidth, firstLineOffset, culture)`: the width is `maxWidth / scale`
/// (a scale of 0 is 1), as `LayoutSnippets` uses it.
pub fn create_wrapped_text_scaled(font: &Font, text: &[u16], scale: f32, max_width: f32, first_line_offset: f32, break_most: bool) -> Vec<u16> {
    let scale = if scale == 0.0 { 1.0 } else { scale };
    create_wrapped_text(font, text, max_width / scale, first_line_offset, break_most)
}

/// `String.Split('\n')`: one more part than there are newlines (an empty text gives one empty part).
pub fn split_newlines(text: &[u16]) -> Vec<Vec<u16>> {
    text.split(|&u| u == 0x0A).map(|p| p.to_vec()).collect()
}

/// `Utils.WordwrapString(text, font, maxWidth, maxLines, out lineAmount)`: the wrapped lines, `max_lines` long (`None` past
/// the amount), and the amount.
pub fn wordwrap_string(font: &Font, text: &[u16], max_width: i32, max_lines: usize, break_most: bool) -> (Vec<Option<Vec<u16>>>, usize) {
    let wrapped = create_wrapped_text(font, text, max_width as f32, 0.0, break_most);
    let parts = split_newlines(&wrapped);
    let amount = parts.len().min(max_lines);
    let mut out: Vec<Option<Vec<u16>>> = vec![None; max_lines];
    for (i, part) in parts.into_iter().take(amount).enumerate() {
        out[i] = Some(part);
    }
    (out, amount)
}

/// The probe's escape for a text in a dump line: backslash, newline, carriage return and tab (`UiLayoutProbe.cs`'s `Esc`).
pub fn esc(units: &[u16]) -> String {
    String::from_utf16_lossy(units).replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}
