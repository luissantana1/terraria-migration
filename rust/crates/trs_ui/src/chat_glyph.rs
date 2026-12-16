//! The glyph snippets in full (plan 70, 8e2c): vanilla's `GlyphTagHandler` (GameContent/UI/Chat/GlyphTagHandler.cs) as pure
//! functions: the key-name table `GlyphIndexes` (26 entries: the `Buttons` names and `RightStickAxis` and `LR`), `GetGlyph(keyName)`,
//! the auto row `GetAutoRow` (0 with Steam off; the Steam branch stops with `ChatError::Blocked`), the row choice
//! (`ForcedStyle`, then `GlyphStyle`, then `GetAutoRow`), the frame of an index (25 flips between 17 and 18 on the shared timer),
//! and the tag text of a glyph (`GenerateTag`). The parse (`[g:n]`, `[gx:n]`, `[gp:n]`, `[gn:n]`) is in `chat.rs` (8b4), and the draw
//! is `textdraw::draw_glyph`, which takes its row and frame from here.
//!
//! Client values (UI only, no snapshot): `GlyphStyle` (the option, default -1; [`GLYPH_STYLE`] here, as the options are not
//! ported) and `GlobalTimeWrappedHourly` (the shared timer: `TextInput::glyph_time`). Compile and unit tests only.

use crate::chat::{ChatError, Kind, Snippet, WHITE};

/// `MaxGlyphs` (GlyphTagHandler.cs): an index below this is a glyph; 26 or more is text.
pub const MAX_GLYPHS: i32 = 26;

/// `GlyphTagHandler.GlyphStyle` (static, default `DefaultGlyphStyle` -1): the row when neither the tag nor the caller forces one.
/// The option that sets it is not ported (a client value to add with the options work), so it is -1 here.
pub const GLYPH_STYLE: i32 = -1;

/// The frame index that flips with the timer (`glyphIndex == 25`, the "LR" glyph).
pub const FLIP_INDEX: i32 = 25;

/// `GlyphIndexes` (GlyphTagHandler.cs 127-215): the key name (the `Buttons` enum name, or `RightStickAxis` and `LR`) and its
/// frame index. Pristine's dictionary has 26 entries, in this order; each index 0 to 25 is used once.
pub const GLYPH_KEYS: [(&str, i32); 26] = [
    ("A", 0),
    ("B", 1),
    ("X", 2),
    ("Y", 3),
    ("Back", 4),
    ("Start", 5),
    ("LeftShoulder", 6),
    ("RightShoulder", 7),
    ("LeftTrigger", 8),
    ("RightTrigger", 9),
    ("LeftStick", 10),
    ("RightStick", 11),
    ("RightStickAxis", 12),
    ("DPadRight", 13),
    ("DPadLeft", 14),
    ("DPadDown", 15),
    ("DPadUp", 16),
    ("LeftThumbstickLeft", 17),
    ("LeftThumbstickRight", 18),
    ("LeftThumbstickUp", 19),
    ("LeftThumbstickDown", 20),
    ("RightThumbstickLeft", 21),
    ("RightThumbstickRight", 22),
    ("RightThumbstickUp", 23),
    ("RightThumbstickDown", 24),
    ("LR", 25),
];

/// `GlyphSnippet.GlyphIndexes.TryGetValue(keyName, out _glyphIndex)`: the index of a key, and 0 for an unknown key (the out
/// parameter is written with its default on a failed lookup).
pub fn glyph_index(key: &str) -> i32 {
    GLYPH_KEYS.iter().find(|(k, _)| *k == key).map_or(0, |(_, i)| *i)
}

/// `GlyphTagHandler.GetGlyph(keyName)`: `new GlyphSnippet(keyName)`, white, no forced style, no tag text, no delete-whole.
pub fn get_glyph(key: &str) -> Snippet {
    let mut s = Snippet::text(&[], WHITE);
    s.kind = Kind::Glyph { index: glyph_index(key), forced_style: -1 };
    s
}

/// `GenerateTag(int index)`: `"[g:" + index + "]"`.
pub fn glyph_tag(index: i32) -> String {
    format!("[g:{index}]")
}

/// `GenerateTag(string keyname)`: the tag of a known key, else the key name itself (the vanilla fallback).
pub fn glyph_tag_for_key(key: &str) -> String {
    match GLYPH_KEYS.iter().find(|(k, _)| *k == key) {
        Some((_, i)) => glyph_tag(*i),
        None => key.to_string(),
    }
}

/// `GlyphSnippet.GetAutoRow()`: with the social mode not Steam it returns 0 (GlyphTagHandler.cs 'SocialMode'). The Steam branch
/// reads the controller's input type (`SteamInput`), which is not ported: it stops with `Blocked` (decision 5 of the 8e2 scope;
/// no Steam, see the memory of 2026-12-10).
pub fn auto_row(steam_mode: bool) -> Result<i32, ChatError> {
    if steam_mode {
        return Err(ChatError::Blocked("GlyphSnippet.GetAutoRow with Steam input (Steam not ported)"));
    }
    Ok(0)
}

/// The row of one draw (`UniqueDraw`, GlyphTagHandler.cs 129-140): `ForcedStyle`, else `GlyphStyle`, else `GetAutoRow()`.
/// A forced style of -1 means none (the default of `GlyphSnippet.ForcedStyle`).
pub fn glyph_row(forced_style: i32, glyph_style: i32, auto: i32) -> i32 {
    let mut num = forced_style;
    if num == -1 {
        num = glyph_style;
    }
    if num == -1 {
        num = auto;
    }
    num
}

/// The frame column of one draw (GlyphTagHandler.cs 141-145): the index, and for index 25 the flip on the shared timer:
/// `GlobalTimeWrappedHourly % 0.6f < 0.3f` gives 17, else 18. `glyph_time` is `Main.GlobalTimeWrappedHourly` (a client value).
pub fn glyph_frame_x(index: i32, glyph_time: f32) -> i32 {
    if index == FLIP_INDEX {
        if glyph_time % 0.6 < 0.3 {
            17
        } else {
            18
        }
    } else {
        index
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::parse_message;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn the_key_table_has_26_entries_and_every_index_0_to_25_once() {
        assert_eq!(GLYPH_KEYS.len(), 26, "pristine GlyphIndexes has 26 entries (the scope said 27: a miscount)");
        let mut idx: Vec<i32> = GLYPH_KEYS.iter().map(|(_, i)| *i).collect();
        idx.sort();
        assert_eq!(idx, (0..26).collect::<Vec<i32>>());
        let mut names: Vec<&str> = GLYPH_KEYS.iter().map(|(k, _)| *k).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 26, "no duplicate key names");
    }

    #[test]
    fn key_names_give_their_frames_and_unknown_keys_give_zero() {
        assert_eq!(glyph_index("A"), 0);
        assert_eq!(glyph_index("Start"), 5);
        assert_eq!(glyph_index("DPadUp"), 16);
        assert_eq!(glyph_index("RightStickAxis"), 12);
        assert_eq!(glyph_index("LR"), 25);
        assert_eq!(glyph_index("Guide"), 0, "an unknown key is index 0 (the failed TryGetValue leaves the default)");
    }

    #[test]
    fn get_glyph_is_a_white_glyph_with_no_forced_style() {
        let s = get_glyph("Start");
        assert_eq!(s.kind, Kind::Glyph { index: 5, forced_style: -1 });
        assert_eq!(s.color, WHITE);
        assert!(s.text.is_empty(), "GetGlyph sets no tag text");
        assert!(!s.delete_whole && !s.check_for_hover);
    }

    #[test]
    fn tag_text_of_an_index_and_of_a_key() {
        assert_eq!(glyph_tag(5), "[g:5]");
        assert_eq!(glyph_tag_for_key("DPadUp"), "[g:16]");
        assert_eq!(glyph_tag_for_key("Guide"), "Guide", "an unknown key is written as the key name");
    }

    #[test]
    fn row_follows_forced_then_style_then_auto() {
        assert_eq!(glyph_row(-1, -1, 0), 0);
        assert_eq!(glyph_row(-1, 2, 0), 2, "GlyphStyle when nothing is forced");
        assert_eq!(glyph_row(1, 2, 0), 1, "a forced style wins");
        assert_eq!(glyph_row(-1, -1, 2), 2, "the auto row when both are -1");
        assert_eq!(glyph_row(0, -1, 2), 0, "a forced 0 is a row, not 'none'");
        assert_eq!(GLYPH_STYLE, -1);
    }

    #[test]
    fn auto_row_is_zero_without_steam_and_blocked_with_it() {
        assert_eq!(auto_row(false), Ok(0));
        assert!(matches!(auto_row(true), Err(ChatError::Blocked(_))));
    }

    #[test]
    fn the_lr_glyph_flips_on_the_shared_timer_at_both_phases() {
        // phase t mod 0.6: below 0.3 is frame 17, from 0.3 on is frame 18 (sample times away from the edges)
        assert_eq!(glyph_frame_x(25, 0.1), 17);
        assert_eq!(glyph_frame_x(25, 0.4), 18);
        assert_eq!(glyph_frame_x(25, 0.7), 17, "the second period");
        assert_eq!(glyph_frame_x(25, 1.0), 18, "the second period, late phase");
        // the other indices are their own frame at any time
        for t in [0.1f32, 0.4, 0.7] {
            assert_eq!(glyph_frame_x(5, t), 5);
            assert_eq!(glyph_frame_x(0, t), 0);
            assert_eq!(glyph_frame_x(24, t), 24);
        }
    }

    #[test]
    fn five_keys_give_their_frames_through_the_draw_rule() {
        let t = 0.1f32; // not the flip phase for LR
        let frames: Vec<i32> = ["A", "Start", "DPadUp", "RightStickAxis", "LR"].iter().map(|k| glyph_frame_x(glyph_index(k), t)).collect();
        assert_eq!(frames, vec![0, 5, 16, 12, 17]);
    }

    #[test]
    fn parsed_glyph_tags_carry_their_forced_style() {
        // The parse is chat.rs (8b4); its glyph snippets are the Kind::Glyph values this module's rows apply to.
        let s = parse_message(&u("[gx:3]"), WHITE).unwrap();
        assert_eq!(s[0].kind, Kind::Glyph { index: 3, forced_style: 0 });
        let s = parse_message(&u("[gn:26][g:2]"), WHITE).unwrap();
        assert_eq!(s[0].kind, Kind::Text, "26 is not a glyph: text");
        assert_eq!(s[1].kind, Kind::Glyph { index: 2, forced_style: -1 });
    }
}
