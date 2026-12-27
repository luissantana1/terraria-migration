//! Chat snippets (plan 70, 8b4 slice 3): vanilla's `ChatManager.ParseMessage` and its tag handlers (`ColorTagHandler`,
//! `NameTagHandler`, `PlainTagHandler`, `GlyphTagHandler` with its three variants), `ChatManager.LayoutSnippets`,
//! `GetStringSize`, `WaveColor`, `Color.Lerp` and `Color.MultiplyRGBA`.
//!
//! The item tag `[i:..]` with a real id is a `Kind::Item` snippet with its options (8e2b; the box and the name are `chat_item`'s,
//! from the caller's defaulted record and affix name). The achievement tag `[a:..]` needs the language and the achievement
//! data (8b5, 15b) and stops with [`ChatError::Blocked`]. A negative item id goes through Item.netDefaults (not ported): Blocked.
//! An item id that is not a real item (0, or at least 6196, or not a number) is plain text, as in vanilla, and is ported.
//!
//! Text is UTF-16 code units, as C# handles strings. The tag grammar is `Regexes.Format` in `UI/Chat/ChatManager.cs`:
//! `(?<!\\)\[(?<tag>[a-zA-Z]{1,10})(\/(?<options>[^:]+))?:(?<text>.+?)(?<!\\)\]`, single-line. It is matched by hand here,
//! because the `regex` crate has no look-behind; `scan` is the leftmost-first match with the same groups.
//!
//! The pulse (`Main.mouseTextColor`, the client's own copy) is an input to the visible colour, as in the probe.

use trs_assets::Font;

use crate::chat_item;
use crate::chat_tags::{parse_item_options, ItemOptions};
use crate::fonts::create_wrapped_text_scaled;

/// RGBA, one byte per channel, as `UiBatch` takes colours.
pub type Rgba = [u8; 4];
pub const WHITE: Rgba = [255, 255, 255, 255];
pub const BLACK: Rgba = [0, 0, 0, 255];

/// `ItemID.Count` (ItemID.cs): item ids from 1 to this minus one are real items.
pub const ITEM_COUNT: i32 = 6196;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatError {
    /// The port stops here: the named vanilla piece is not ported yet (the plan's blocked list says which step).
    Blocked(&'static str),
}

/// The snippet class: `TextSnippet` (a handler's or plain text), `PlainSnippet` (after `ConvertNormalSnippets`) or
/// `GlyphSnippet` (a glyph tag; `forced_style` is `ForcedStyle`, -1 for the default style).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Plain,
    Glyph { index: i32, forced_style: i32 },
    /// `ItemSnippet` (ItemTagHandler.cs 16-62): the item id of a real item (1 to `ITEM_COUNT` - 1). Its options are in
    /// `Snippet::item`; its box is drawn by `chat_item` (8e2b) and its text (`[name (stack)]`) needs the item's name.
    Item { id: i32 },
}

/// `TextSnippet` and its subclasses, as data. `text_original` is `TextOriginal`.
#[derive(Clone, Debug, PartialEq)]
pub struct Snippet {
    pub kind: Kind,
    pub text: Vec<u16>,
    pub text_original: Vec<u16>,
    pub color: Rgba,
    pub check_for_hover: bool,
    pub delete_whole: bool,
    pub use_raw_color: bool,
    /// The parsed options of an item tag (`Kind::Item` only): the stack and the prefixes, in order (`chat_tags::parse_item_options`).
    pub item: Option<ItemOptions>,
}

impl Snippet {
    /// `new TextSnippet(text, color)`: the original text is the text.
    pub fn text(text: &[u16], color: Rgba) -> Self {
        Snippet { kind: Kind::Text, text: text.to_vec(), text_original: text.to_vec(), color, check_for_hover: false, delete_whole: false, use_raw_color: false, item: None }
    }

    /// The C# class name, as the probe prints it.
    pub fn class_name(&self) -> &'static str {
        match self.kind {
            Kind::Text => "TextSnippet",
            Kind::Plain => "PlainSnippet",
            Kind::Glyph { .. } => "GlyphSnippet",
            Kind::Item { .. } => "ItemSnippet",
        }
    }

    /// `GetVisibleColor`: a plain snippet returns its colour; the others are waved unless they use the raw colour.
    pub fn visible_color(&self, pulse: u8) -> Rgba {
        if self.kind == Kind::Plain || self.use_raw_color {
            self.color
        } else {
            wave_color(self.color, pulse)
        }
    }

    /// `CopyMorph(newText)`: a clone with another text.
    pub fn copy_morph(&self, text: &[u16]) -> Snippet {
        let mut s = self.clone();
        s.text = text.to_vec();
        s
    }
}

/// `ChatManager.ConvertNormalSnippets`: a plain `TextSnippet` becomes a `PlainSnippet`, whose original text is its text.
pub fn convert_normal_snippets(snippets: &mut [Snippet]) {
    for s in snippets.iter_mut() {
        if s.kind == Kind::Text {
            s.kind = Kind::Plain;
            s.text_original = s.text.clone();
            s.check_for_hover = false;
            s.delete_whole = false;
            s.use_raw_color = false;
        }
    }
}

/// `ChatManager.WaveColor`: the colour lerped towards black by the pulse, its alpha the pulse.
pub fn wave_color(color: Rgba, pulse: u8) -> Rgba {
    let num = pulse as f32 / 255.0;
    let mut out = color_lerp(color, BLACK, 1.0 - num);
    out[3] = pulse;
    out
}

/// `Color.Lerp(a, b, amount)`: the amount clamped to 0..1, then each channel `(int)MathHelper.Lerp(a, b, amount)`.
pub fn color_lerp(a: Rgba, b: Rgba, amount: f32) -> Rgba {
    let t = amount.clamp(0.0, 1.0);
    let ch = |i: usize| -> u8 {
        let x = a[i] as f32;
        let y = b[i] as f32;
        ((x + (y - x) * t) as i32).clamp(0, 255) as u8
    };
    [ch(0), ch(1), ch(2), ch(3)]
}

/// `Utils.MultiplyRGBA`: each channel `(byte)((float)(a * b) / 255f)`.
pub fn multiply_rgba(a: Rgba, b: Rgba) -> Rgba {
    let ch = |i: usize| -> u8 { ((a[i] as i32 * b[i] as i32) as f32 / 255.0) as u8 };
    [ch(0), ch(1), ch(2), ch(3)]
}

const CR: u16 = b'\r' as u16;
const LF: u16 = b'\n' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const OPEN: u16 = b'[' as u16;
const CLOSE: u16 = b']' as u16;
const SLASH: u16 = b'/' as u16;
const COLON: u16 = b':' as u16;

/// One match of `Regexes.Format`: whole match, tag, options (empty when absent) and text, as ranges of the text.
#[derive(Clone, Copy, Debug)]
struct Hit {
    start: usize,
    end: usize,
    tag: (usize, usize),
    options: (usize, usize),
    text: (usize, usize),
}

fn is_ascii_letter(u: u16) -> bool {
    (u >= b'a' as u16 && u <= b'z' as u16) || (u >= b'A' as u16 && u <= b'Z' as u16)
}

/// The match that starts at `pos` (a `[` not preceded by a backslash), or `None`.
fn match_at(text: &[u16], pos: usize) -> Option<Hit> {
    let n = text.len();
    let mut j = pos + 1;
    while j < n && is_ascii_letter(text[j]) {
        j += 1;
    }
    let tag_len = j - (pos + 1);
    if tag_len == 0 || tag_len > 10 {
        return None;
    }
    // `(\/(?<options>[^:]+))?:` : the options run to the first colon, and must not be empty.
    let (options, colon) = if j < n && text[j] == SLASH {
        let k = j + 1;
        let c = (k..n).find(|&m| text[m] == COLON)?;
        if c == k {
            return None;
        }
        ((k, c), c)
    } else if j < n && text[j] == COLON {
        ((j, j), j)
    } else {
        return None;
    };
    // `.+?(?<!\\)\]` : the shortest text (at least one unit) that ends at a `]` not preceded by a backslash.
    let t0 = colon + 1;
    let mut e = t0 + 1;
    loop {
        if e >= n {
            return None;
        }
        if text[e] == CLOSE && text[e - 1] != BACKSLASH {
            break;
        }
        e += 1;
    }
    Some(Hit { start: pos, end: e + 1, tag: (pos + 1, j), options, text: (t0, e) })
}

/// All matches, left to right, each search starting after the previous match.
fn scan(text: &[u16]) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut pos = 0;
    while pos < text.len() {
        if text[pos] == OPEN && (pos == 0 || text[pos - 1] != BACKSLASH) {
            if let Some(h) = match_at(text, pos) {
                pos = h.end;
                hits.push(h);
                continue;
            }
        }
        pos += 1;
    }
    hits
}

/// `Regexes.Format.IsMatch(text)`: the text has at least one tag (`ChatManager.MayNeedParsing` without its carriage-return rule).
pub fn has_tag(text: &[u16]) -> bool {
    !scan(text).is_empty()
}

/// Ordinal, non-overlapping `Replace(from, to)` on UTF-16 units.
fn replace_seq(s: &[u16], from: &str, to: &str) -> Vec<u16> {
    let f: Vec<u16> = from.encode_utf16().collect();
    let t: Vec<u16> = to.encode_utf16().collect();
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if i + f.len() <= s.len() && s[i..i + f.len()] == f[..] {
            out.extend_from_slice(&t);
            i += f.len();
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

/// `int.TryParse(s)` with `NumberStyles.Integer`: surrounding white space (0x09..=0x0D, 0x20), an optional sign, digits;
/// out of the int range is a failure.
pub fn cs_int(units: &[u16]) -> Option<i32> {
    let white = |u: u16| u == 0x20 || (0x09..=0x0D).contains(&u);
    let n = units.len();
    let mut i = 0;
    while i < n && white(units[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < n && (units[i] == b'-' as u16 || units[i] == b'+' as u16) {
        negative = units[i] == b'-' as u16;
        i += 1;
    }
    let digits_start = i;
    let mut v: i64 = 0;
    while i < n && (b'0' as u16..=b'9' as u16).contains(&units[i]) {
        v = v * 10 + (units[i] - b'0' as u16) as i64;
        if v > 2_147_483_648 {
            return None;
        }
        i += 1;
    }
    if i == digits_start {
        return None;
    }
    while i < n && white(units[i]) {
        i += 1;
    }
    if i != n {
        return None;
    }
    let v = if negative { -v } else { v };
    if v < i32::MIN as i64 || v > i32::MAX as i64 {
        return None;
    }
    Some(v as i32)
}

/// `int.TryParse(s, NumberStyles.AllowHexSpecifier)`: hex digits only, no white space or sign; up to eight digits, read
/// as the two's complement of an unsigned 32-bit value (an overflow is a failure).
pub fn cs_hex(units: &[u16]) -> Option<i32> {
    if units.is_empty() {
        return None;
    }
    let mut v: u64 = 0;
    for &u in units {
        let d = match u {
            0x30..=0x39 => (u - 0x30) as u64,
            0x41..=0x46 => (u - 0x41 + 10) as u64,
            0x61..=0x66 => (u - 0x61 + 10) as u64,
            _ => return None,
        };
        v = v * 16 + d;
        if v > 0xFFFF_FFFF {
            return None;
        }
    }
    Some(v as u32 as i32)
}

/// The tag handlers registered by `Initializers/ChatInitializer.cs`, by lower-case name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handler {
    Color,
    Item,
    Name,
    Achievement,
    Glyph,
    GlyphXbox,
    GlyphPs,
    GlyphSwitch,
}

fn handler_for(tag: &[u16]) -> Option<Handler> {
    let lower: String = tag.iter().map(|&u| (u as u8 as char).to_ascii_lowercase()).collect();
    Some(match lower.as_str() {
        "c" | "color" => Handler::Color,
        "i" | "item" => Handler::Item,
        "n" | "name" => Handler::Name,
        "a" | "achievement" => Handler::Achievement,
        "g" | "glyph" => Handler::Glyph,
        "gx" => Handler::GlyphXbox,
        "gp" => Handler::GlyphPs,
        "gn" => Handler::GlyphSwitch,
        _ => return None,
    })
}

/// One handler's `Parse(text, baseColor, options)`.
fn parse_tag(h: Handler, text: &[u16], base: Rgba, options: &[u16]) -> Result<Snippet, ChatError> {
    match h {
        // ColorTagHandler: `new TextSnippet(text)` (white), coloured only when the options are a hex number.
        Handler::Color => {
            let mut s = Snippet::text(text, WHITE);
            if let Some(v) = cs_hex(options) {
                s.color = [((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8, 255];
            }
            Ok(s)
        }
        // NameTagHandler: "<" + the name with its escapes undone + ">", in the base colour.
        Handler::Name => {
            let inner = replace_seq(&replace_seq(text, "\\[", "["), "\\]", "]");
            let mut v = vec![b'<' as u16];
            v.extend_from_slice(&inner);
            v.push(b'>' as u16);
            Ok(Snippet::text(&v, base))
        }
        // GlyphTagHandler and its variants: a number below 26 is a glyph, anything else is white text.
        Handler::Glyph | Handler::GlyphXbox | Handler::GlyphPs | Handler::GlyphSwitch => {
            let (forced_style, name) = match h {
                Handler::GlyphXbox => (0, "gx"),
                Handler::GlyphPs => (1, "gp"),
                Handler::GlyphSwitch => (2, "gn"),
                _ => (-1, "g"),
            };
            match cs_int(text) {
                Some(index) if index < 26 => {
                    let mut s = Snippet::text(&[], WHITE);
                    s.kind = Kind::Glyph { index, forced_style };
                    s.text = format!("[{}:{}]", name, index).encode_utf16().collect();
                    s.delete_whole = true;
                    Ok(s)
                }
                _ => Ok(Snippet::text(text, WHITE)),
            }
        }
        // ItemTagHandler: an id that is not a real item is white text. A real item is an item snippet (`Kind::Item`) with its
        // options; its name and its box are resolved by `chat_item` (the defaulted record and the affix name are the caller's
        // inputs). A negative id goes through Item.netDefaults, which is not ported.
        Handler::Item => match cs_int(text) {
            Some(v) if v < 0 => Err(ChatError::Blocked("[i:n] with a negative id (Item.netDefaults, not ported)")),
            Some(v) if v > 0 && v < terraria_rs::item::modded::count() => {
                let mut s = Snippet::text(&[], WHITE);
                s.kind = Kind::Item { id: v };
                s.item = Some(parse_item_options(options));
                s.check_for_hover = true;
                s.delete_whole = true;
                Ok(s)
            }
            _ => Ok(Snippet::text(text, WHITE)),
        },
        // AchievementTagHandler: the achievement's friendly name in LightBlue (hoverable), or the tag's text as plain text when the
        // name is not an achievement. The names are the caller's (`set_achievement_names`, from the host's list and the language).
        Handler::Achievement => {
            let key = String::from_utf16_lossy(text);
            let friendly = ACHIEVEMENT_NAMES.lock().ok().and_then(|m| m.get(&key).cloned());
            match friendly {
                Some(f) => {
                    let units: Vec<u16> = f.encode_utf16().collect();
                    let mut s = Snippet::text(&units, [173, 216, 230, 255]);
                    s.check_for_hover = true;
                    Ok(s)
                }
                None => Ok(Snippet::text(text, WHITE)),
            }
        }
    }
}

static ACHIEVEMENT_NAMES: std::sync::Mutex<std::collections::BTreeMap<String, String>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// The achievements' internal names and friendly names (`Achievement.Name` and `FriendlyName.Value`) for the `[a:NAME]` chat tag.
pub fn set_achievement_names(names: impl IntoIterator<Item = (String, String)>) {
    if let Ok(mut m) = ACHIEVEMENT_NAMES.lock() {
        *m = names.into_iter().collect();
    }
}

/// `ChatManager.ParseMessage`: the text as snippets, the tags parsed by their handlers, the rest as text in `base`.
pub fn parse_message(text: &[u16], base: Rgba) -> Result<Vec<Snippet>, ChatError> {
    let cleaned: Vec<u16> = text.iter().copied().filter(|&u| u != CR).collect();
    let mut out = Vec::new();
    let mut num = 0;
    for hit in scan(&cleaned) {
        if hit.start > num {
            out.push(Snippet::text(&cleaned[num..hit.start], base));
        }
        num = hit.end;
        let tag = &cleaned[hit.tag.0..hit.tag.1];
        let inner = replace_seq(&cleaned[hit.text.0..hit.text.1], "\\]", "]");
        let options = &cleaned[hit.options.0..hit.options.1];
        match handler_for(tag) {
            Some(h) => {
                let mut s = parse_tag(h, &inner, base, options)?;
                s.text_original = cleaned[hit.start..hit.end].to_vec();
                out.push(s);
            }
            None => out.push(Snippet::text(&inner, base)),
        }
    }
    if cleaned.len() > num {
        out.push(Snippet::text(&cleaned[num..], base));
    }
    Ok(out)
}

/// `PositionedSnippet`: a snippet placed in a layout. `orig_index` is the index of its source snippet, `line` the line.
#[derive(Clone, Debug, PartialEq)]
pub struct Positioned {
    pub snippet: Snippet,
    pub orig_index: usize,
    pub line: usize,
    pub position: [f32; 2],
    pub size: [f32; 2],
}

/// `UniqueDraw(justCheckingSize: true)`: the size of a snippet drawn by its own code (a glyph is 26 by 26 at the scale, an item
/// is 32 by 32 at the scale times 0.75: ItemTagHandler.cs 36-62), or `None` for text.
fn unique_size(s: &Snippet, scale: f32, glyph_scale: f32) -> Option<[f32; 2]> {
    match s.kind {
        Kind::Glyph { .. } => {
            // GlyphSnippet.UniqueDraw: `scale *= GlyphsScale` (1 in ordinary draws), then `Vector2(26) * scale`.
            let sc = scale * glyph_scale;
            Some([26.0 * sc, 26.0 * sc])
        }
        Kind::Item { .. } => {
            // ItemSnippet.UniqueDraw: `scale *= 0.75f`, then `Vector2(32) * scale`.
            let sc = scale * chat_item::ITEM_SNIPPET_SCALE;
            Some([32.0 * sc, 32.0 * sc])
        }
        Kind::Text | Kind::Plain => None,
    }
}

/// `ChatManager.LayoutSnippets`: each snippet placed on lines, wrapped to `max_width` (negative: no wrap). The culture is
/// an input (`break_most` is `BreaksBetweenMostGlyphs` of the culture, see `fonts`).
pub fn layout_snippets(font: &Font, snippets: &[Snippet], scale: [f32; 2], max_width: f32, break_most: bool) -> Vec<Positioned> {
    layout_snippets_glyphs(font, snippets, scale, max_width, break_most, 1.0)
}

/// `layout_snippets` with the glyph scale of `GlyphTagHandler.GlyphsScale` (vanilla's static, 1 in an ordinary draw): a glyph
/// is 26 times its scale times `glyph_scale`, so the measure and the draw agree.
pub fn layout_snippets_glyphs(font: &Font, snippets: &[Snippet], scale: [f32; 2], max_width: f32, break_most: bool, glyph_scale: f32) -> Vec<Positioned> {
    let mut out = Vec::new();
    let mut line = 0usize;
    let mut pos = [0.0f32, 0.0f32];
    let unique_scale = scale[0].min(scale[1]);
    let line_height = |sy: f32| font.line_spacing as f32 * sy;
    for (i, sn) in snippets.iter().enumerate() {
        if let Some(size) = unique_size(sn, unique_scale, glyph_scale) {
            if max_width >= 0.0 && pos[0] + size[0] > max_width {
                pos[0] = 0.0;
                pos[1] += line_height(scale[1]);
                line += 1;
            }
            out.push(Positioned { snippet: sn.clone(), orig_index: i, line, position: pos, size });
            pos[0] += size[0];
        } else {
            let text = create_wrapped_text_scaled(font, &sn.text, scale[0], max_width, pos[0], break_most);
            let mut num = 0usize;
            loop {
                let sep = text[num..].iter().position(|&u| u == LF).map(|p| p + num);
                let end = sep.unwrap_or(text.len());
                if end > num {
                    let seg = &text[num..end];
                    let (w, h) = font.measure_units(seg);
                    let size = [w * scale[0], h * scale[1]];
                    out.push(Positioned { snippet: sn.copy_morph(seg), orig_index: i, line, position: pos, size });
                    pos[0] += size[0];
                }
                match sep {
                    None => break,
                    Some(s) => {
                        pos[0] = 0.0;
                        pos[1] += line_height(scale[1]);
                        line += 1;
                        num = s + 1;
                    }
                }
            }
        }
    }
    out
}

/// `ChatManager.GetStringSize(IEnumerable<PositionedSnippet>)`: the largest right and bottom edge, from zero.
pub fn string_size(placed: &[Positioned]) -> [f32; 2] {
    let mut z = [0.0f32, 0.0f32];
    for p in placed {
        z[0] = z[0].max(p.position[0] + p.size[0]);
        z[1] = z[1].max(p.position[1] + p.size[1]);
    }
    z
}

/// `ChatManager.GetStringSize(font, text, baseScale, maxWidth)`: parse with the base colour white, lay out, measure.
pub fn string_size_of_text(font: &Font, text: &[u16], scale: [f32; 2], max_width: f32, break_most: bool) -> Result<[f32; 2], ChatError> {
    let snippets = parse_message(text, WHITE)?;
    Ok(string_size(&layout_snippets(font, &snippets, scale, max_width, break_most)))
}
