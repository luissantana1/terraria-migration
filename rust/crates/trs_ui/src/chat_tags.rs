//! Chat tag pieces that are pure (plan 70, 8e2a): the item tag's options grammar (`ItemTagHandler.Parse`, the `s`/`x` stack and
//! the `p` prefix), the clamps it applies, the item snippet's text (`ItemSnippet`), and the fixture tests of the tag parser
//! (`chat::parse_message`, `ChatManager.ParseMessage` and the handlers).
//!
//! The parser itself is in `chat.rs` (8b4 slice 3); nothing here changes it. The item snippet's colour, slot draw and hover are
//! 8e2b (they need the item defaults and the slot draw). Compile and unit tests only (VALIDATION_RULES item 1).

use crate::chat::cs_int;

/// `PrefixID.Count` (pristine `ID/PrefixID.cs` 206): the upper bound of the `p` option's clamp.
pub const PREFIX_COUNT: i32 = 98;

const COMMA: u16 = b',' as u16;

/// The options of an item tag after `ItemTagHandler.Parse`'s loop: the last `s` or `x` entry that parsed as an integer (a stack
/// is an assignment), and EVERY `p` entry that parsed, in order (each one is an `item.Prefix(...)` call, and each call changes the
/// item's stats again, so `p1,p1` is two prefix applications). The raw values: the clamps are [`clamp_stack`] and [`clamp_prefix`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemOptions {
    pub stack: Option<i32>,
    pub prefixes: Vec<i32>,
}

/// `options.Split(',')`, each non-empty entry read by its first character (lower case only, as the C# switch):
/// `s` and `x` take `int.TryParse(rest)` as the stack, `p` takes it as the prefix. Any other entry is ignored.
pub fn parse_item_options(options: &[u16]) -> ItemOptions {
    let mut out = ItemOptions::default();
    for entry in options.split(|&u| u == COMMA) {
        let Some((&first, rest)) = entry.split_first() else {
            continue;
        };
        match first {
            0x73 | 0x78 => {
                if let Some(v) = cs_int(rest) {
                    out.stack = Some(v);
                }
            }
            0x70 => {
                if let Some(v) = cs_int(rest) {
                    out.prefixes.push(v);
                }
            }
            _ => {}
        }
    }
    out
}

/// `item.stack = Utils.Clamp(raw, 1, item.maxStack)`.
pub fn clamp_stack(raw: i32, max_stack: i32) -> i32 {
    if raw < 1 {
        1
    } else if raw > max_stack {
        max_stack
    } else {
        raw
    }
}

/// `item.Prefix((byte)Utils.Clamp(raw, 0, PrefixID.Count))`: the value passed on (whether the item takes it is `Item.Prefix`'s).
pub fn clamp_prefix(raw: i32) -> i32 {
    raw.clamp(0, PREFIX_COUNT)
}

/// The text of `ItemSnippet`: `"[" + item.AffixName() + " (" + stack + ")" (only when stack > 1) + "]"`. The affix name is the
/// caller's input (`trs_lang` `affix_name`, 8b5).
pub fn item_snippet_text(affix_name: &[u16], stack: i32) -> Vec<u16> {
    let mut out: Vec<u16> = vec![b'[' as u16];
    out.extend_from_slice(affix_name);
    if stack > 1 {
        out.extend(format!(" ({})", stack).encode_utf16());
    }
    out.push(b']' as u16);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{parse_message, Kind, Rgba, Snippet, WHITE};

    const BASE: Rgba = [1, 2, 3, 255];
    const RED: Rgba = [255, 0, 0, 255];
    const GREEN: Rgba = [0, 255, 0, 255];

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn parse(s: &str) -> Vec<Snippet> {
        parse_message(&u(s), BASE).expect("no blocked tag in this fixture")
    }

    /// (text, colour, class) of each segment: the form the expected lists are written in.
    fn segs(list: &[Snippet]) -> Vec<(String, Rgba, &'static str)> {
        list.iter().map(|s| (String::from_utf16(&s.text).unwrap(), s.color, s.class_name())).collect()
    }

    fn t(text: &str, color: Rgba) -> (String, Rgba, &'static str) {
        (text.to_string(), color, "TextSnippet")
    }

    fn plain(text: &str, color: Rgba) -> (String, Rgba, &'static str) {
        (text.to_string(), color, "PlainSnippet")
    }

    #[test]
    fn plain_text_is_one_segment_in_the_base_colour() {
        // ParseMessage: no match, so `text.Length > num` adds the whole text as a TextSnippet in baseColor.
        assert_eq!(segs(&parse("hello world")), vec![t("hello world", BASE)]);
        assert_eq!(segs(&parse("")), Vec::new());
    }

    #[test]
    fn colour_tag_is_a_segment_with_its_hex_colour() {
        // ColorTagHandler: `int.TryParse(options, AllowHexSpecifier)` gives 0xFF0000 = red; the text before and after is base.
        assert_eq!(
            segs(&parse("a[c/FF0000:red]b")),
            vec![t("a", BASE), t("red", RED), t("b", BASE)]
        );
        // lower-case hex, and the top byte is dropped (alpha is always 255 from `new Color(r, g, b)`).
        assert_eq!(segs(&parse("[c/00ff00:x]")), vec![t("x", GREEN)]);
        assert_eq!(segs(&parse("[c/80FF40:x]")), vec![t("x", [128, 255, 64, 255])]);
    }

    #[test]
    fn colour_tag_with_a_bad_hex_is_white_not_base() {
        // `TryParse` fails: the snippet keeps `new TextSnippet(text)`, whose colour is White.
        assert_eq!(segs(&parse("[c/zz:x]")), vec![t("x", WHITE)]);
        assert_eq!(segs(&parse("[c/-1:x]")), vec![t("x", WHITE)]);
        // nine hex digits overflow the 32-bit read: a failure, so white.
        assert_eq!(segs(&parse("[c/1FFFFFFFF:x]")), vec![t("x", WHITE)]);
    }

    #[test]
    fn tag_text_ends_at_the_first_unescaped_close_bracket() {
        // Non-greedy `.+?`: a nested `[n:Bob` ends at the first `]`. There is no nesting: the rest, `b]`, is plain base text.
        assert_eq!(
            segs(&parse("[c/FF0000:a[n:Bob]b]")),
            vec![t("a[n:Bob", RED), t("b]", BASE)]
        );
    }

    #[test]
    fn unknown_tag_is_its_text_in_the_base_colour() {
        // `GetHandler` is null: `new TextSnippet(text2, baseColor)`, the tag name is dropped.
        assert_eq!(segs(&parse("[x:abc]")), vec![t("abc", BASE)]);
        assert_eq!(segs(&parse("<[zz/q:abc]>")), vec![t("<", BASE), t("abc", BASE), t(">", BASE)]);
    }

    #[test]
    fn escaped_brackets_are_not_tags() {
        // The lookbehind `(?<!\\)\[`: a `[` after a backslash starts nothing, and the text stays as written (no unescape outside tags).
        assert_eq!(segs(&parse("\\[c/FF0000:x]")), vec![t("\\[c/FF0000:x]", BASE)]);
        // An escaped `]` inside a tag's text does not close it; `Replace("\\]", "]")` runs before the handler.
        assert_eq!(segs(&parse("[n:Ann\\]x]")), vec![t("<Ann]x>", BASE)]);
        // The name handler undoes `\[` as well (after the ParseMessage unescape of `\]`).
        assert_eq!(segs(&parse("[n:a\\[b]")), vec![t("<a[b>", BASE)]);
    }

    #[test]
    fn tags_that_do_not_match_the_grammar_are_plain_text() {
        // empty text: `.+?` needs one character, and the only `]` is that character.
        assert_eq!(segs(&parse("[c/FF0000:]")), vec![t("[c/FF0000:]", BASE)]);
        // empty options: `[^:]+` needs one character.
        assert_eq!(segs(&parse("[c/:x]")), vec![t("[c/:x]", BASE)]);
        // no colon after the options.
        assert_eq!(segs(&parse("[c/FF0000x]")), vec![t("[c/FF0000x]", BASE)]);
        // 11 letters: the tag name is 1 to 10 letters, so the match fails at this `[`.
        assert_eq!(segs(&parse("[abcdefghijk:x]")), vec![t("[abcdefghijk:x]", BASE)]);
        // the full word `achievement` is 11 letters too: not a tag (the handler is registered under the full name).
        assert_eq!(segs(&parse("[achievement:Ach]")), vec![t("[achievement:Ach]", BASE)]);
    }

    #[test]
    fn item_tag_with_a_non_number_is_white_text_and_ignores_options() {
        // `int.TryParse("abc")` fails, item.type stays 0: `new TextSnippet(text)`, White, and the options are not read.
        assert_eq!(segs(&parse("[i/s5,p3:abc]")), vec![t("abc", WHITE)]);
        // ids that are not real items (0, and ItemID.Count = 6196 and up: SetDefaults sets type 0): white text.
        assert_eq!(segs(&parse("[i:0]")), vec![t("0", WHITE)]);
        assert_eq!(segs(&parse("[i:6196]")), vec![t("6196", WHITE)]);
    }

    #[test]
    fn glyph_tags_and_their_variants() {
        // `[g:5]`: a GlyphSnippet (ForcedStyle -1), Text "[g:5]", DeleteWhole, White.
        let g = parse("[g:5]");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].kind, Kind::Glyph { index: 5, forced_style: -1 });
        assert_eq!(g[0].text, u("[g:5]"));
        assert!(g[0].delete_whole);
        assert_eq!(g[0].color, WHITE);
        // the three variants: gx forces style 0, gp 1, gn 2; their Text is the tag as written.
        for (tag, style) in [("gx", 0), ("gp", 1), ("gn", 2)] {
            let s = parse(&format!("[{}:3]", tag));
            assert_eq!(s[0].kind, Kind::Glyph { index: 3, forced_style: style }, "{}", tag);
            assert_eq!(s[0].text, u(&format!("[{}:3]", tag)));
        }
        // 26 and up is not a glyph: white text (`result >= 26`).
        assert_eq!(segs(&parse("[g:26]")), vec![t("26", WHITE)]);
        // the text is "[g:" + result + "]": the parsed number, so leading zeros go.
        assert_eq!(parse("[g:007]")[0].text, u("[g:7]"));
        // two glyph tags in a row: no text segment between them.
        let two = parse("[g:1][g:2]");
        assert_eq!(two.len(), 2);
        assert_eq!(two[0].kind, Kind::Glyph { index: 1, forced_style: -1 });
        assert_eq!(two[1].kind, Kind::Glyph { index: 2, forced_style: -1 });
    }

    #[test]
    fn carriage_returns_are_removed_before_matching() {
        // `text.Replace("\r", "")` runs first: the newline stays, the carriage return goes.
        assert_eq!(segs(&parse("x\r\ny")), vec![t("x\ny", BASE)]);
        assert_eq!(segs(&parse("[c/00FF00:x]\r\n")), vec![t("x", GREEN), t("\n", BASE)]);
    }

    #[test]
    fn item_options_grammar() {
        let o = |s: &str| parse_item_options(&u(s));
        assert_eq!(o(""), ItemOptions::default());
        assert_eq!(o("s5"), ItemOptions { stack: Some(5), prefixes: vec![] });
        assert_eq!(o("x5"), ItemOptions { stack: Some(5), prefixes: vec![] });
        assert_eq!(o("p3"), ItemOptions { stack: None, prefixes: vec![3] });
        assert_eq!(o("s5,p3"), ItemOptions { stack: Some(5), prefixes: vec![3] });
        // the last stack wins; every prefix entry is kept, in order (each one is an Item.Prefix call); an unknown entry and an
        // upper-case letter are ignored.
        assert_eq!(o("s5,s9,S7,q1"), ItemOptions { stack: Some(9), prefixes: vec![] });
        assert_eq!(o("p1,P2,p3,p1"), ItemOptions { stack: None, prefixes: vec![1, 3, 1] });
        // empty entries are skipped; a bare letter has no number; int.TryParse allows white space and a sign.
        assert_eq!(o(",,p"), ItemOptions::default());
        assert_eq!(o("s 6 ,p+4"), ItemOptions { stack: Some(6), prefixes: vec![4] });
        // a number out of the int range is a failure.
        assert_eq!(o("s99999999999"), ItemOptions::default());
    }

    #[test]
    fn stack_and_prefix_clamps() {
        assert_eq!(clamp_stack(0, 999), 1);
        assert_eq!(clamp_stack(-4, 999), 1);
        assert_eq!(clamp_stack(5, 999), 5);
        assert_eq!(clamp_stack(5000, 999), 999);
        assert_eq!(clamp_prefix(-1), 0);
        assert_eq!(clamp_prefix(3), 3);
        assert_eq!(clamp_prefix(99), PREFIX_COUNT);
        assert_eq!(PREFIX_COUNT, 98);
    }

    #[test]
    fn item_snippet_text_with_and_without_stack() {
        assert_eq!(item_snippet_text(&u("Iron Sword"), 1), u("[Iron Sword]"));
        assert_eq!(item_snippet_text(&u("Iron Sword"), 5), u("[Iron Sword (5)]"));
        assert_eq!(item_snippet_text(&u("Mana Potion"), 0), u("[Mana Potion]"));
    }
}
