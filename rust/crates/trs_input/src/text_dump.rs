//! Plan 71, probe pass E1: the English lookup of the text dump tests (test only). The `write_*_text_dump` tests of
//! instructions.rs, item_slot_instructions.rs and pages_inventory.rs (all ignored, run with `--ignored`) write the same
//! line format as the vanilla probe (csharp/spike/headless/TextProbe.cs), and tools/text-dump-check.py compares them.
//!
//! The English texts come from `tools/text-dump-tables.py` (the en-US JSON, `{$key}` resolved): a TSV named by the env
//! `TRS_TEXT_TABLES`. A key missing from the table panics: vanilla would show the key itself, which a dump must not hide.
//! The glyph tags are vanilla's `GlyphTagHandler.GenerateTag(string)`: [`GLYPHS`] (the 26 entries of GlyphIndexes, as the
//! instructions.rs tests have them) for a known key, else the key name itself.

use std::collections::HashMap;

use crate::instructions::InstructionLookup;

/// vanilla's `GlyphTagHandler.GlyphIndexes` (the 26 gamepad buttons and sticks, GlyphTagHandler.cs 160-215).
pub const GLYPHS: [(&str, i32); 26] = [
    ("A", 0), ("B", 1), ("X", 2), ("Y", 3), ("Back", 4), ("Start", 5), ("LeftShoulder", 6), ("RightShoulder", 7),
    ("LeftTrigger", 8), ("RightTrigger", 9), ("LeftStick", 10), ("RightStick", 11), ("RightStickAxis", 12),
    ("DPadRight", 13), ("DPadLeft", 14), ("DPadDown", 15), ("DPadUp", 16), ("LeftThumbstickLeft", 17),
    ("LeftThumbstickRight", 18), ("LeftThumbstickUp", 19), ("LeftThumbstickDown", 20), ("RightThumbstickLeft", 21),
    ("RightThumbstickRight", 22), ("RightThumbstickUp", 23), ("RightThumbstickDown", 24), ("LR", 25),
];

/// The English lookup of a dump: the TSV texts and the glyph table given by the caller (`&[]`: no glyphs).
pub struct TsvEnglish {
    texts: HashMap<String, String>,
    glyphs: &'static [(&'static str, i32)],
}

impl TsvEnglish {
    /// Reads `TRS_TEXT_TABLES` (the path of `english.tsv`).
    pub fn load(glyphs: &'static [(&'static str, i32)]) -> Self {
        let path = std::env::var("TRS_TEXT_TABLES").expect("TRS_TEXT_TABLES must name english.tsv (tools/text-dump-tables.py)");
        let text = std::fs::read_to_string(&path).expect("read english.tsv");
        let mut texts = HashMap::new();
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('\t') {
                texts.insert(unescape(k), unescape(v));
            }
        }
        TsvEnglish { texts, glyphs }
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

impl InstructionLookup for TsvEnglish {
    fn text(&self, key: &str) -> String {
        match self.texts.get(key) {
            Some(v) => v.clone(),
            None => panic!("no English text for {key}"),
        }
    }

    fn glyph_tag(&self, key: &str) -> String {
        match self.glyphs.iter().find(|(k, _)| *k == key) {
            Some((_, i)) => format!("[g:{i}]"),
            None => key.to_string(),
        }
    }

    fn link_instructions(&self) -> String {
        String::new()
    }
}
