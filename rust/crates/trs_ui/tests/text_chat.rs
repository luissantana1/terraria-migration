//! The chat check (plan 70, 8b4 slice 3): `trs_ui::chat` (vanilla's `ChatManager.ParseMessage`, the tag handlers, `LayoutSnippets`,
//! `GetStringSize`, `WaveColor`) against the probe's `[ui-text]` lines (`UiLayoutProbe.cs`, `UI_TEXT_SPEC`) on the tag rows of
//! `csharp/spike/headless/ui_text_fixtures.tsv`. The reference `tests/data/text_vanilla_chat.txt` is those lines without the
//! prefix: `parse`, `wave`, `snip` (the parse and the snippets, at pulse 0), then `layout` and `lpos` (the positioned snippets,
//! as f32 bits) for each font, scale and line width. The item rows that are a real item id (`i_ok`, `i_last`, `i_opts`, `i_x2`)
//! are not in the reference: they parse to an item snippet (`Kind::Item`, 8e2b, see `real_item_tags_are_item_snippets`); the box is `chat_item`'s.
//!
//! Needs the game's install (`AssetRoot::find`). Without it the test is skipped, unless `TRS_REQUIRE_GPU=1` is set.

use trs_assets::{AssetRoot, Font};
use trs_ui::chat::{layout_snippets, parse_message, string_size, wave_color, ChatError, Kind, Positioned, Snippet, WHITE};
use trs_ui::fonts::esc;

const SPEC: &str = include_str!("../../../../csharp/spike/headless/ui_text_fixtures.tsv");
const VANILLA: &str = include_str!("data/text_vanilla_chat.txt");

/// The probe's five fonts, by its label, and their asset paths.
const FONTS: [(&str, &str); 5] = [
    ("ItemStack", "Fonts/Item_Stack"),
    ("MouseText", "Fonts/Mouse_Text"),
    ("DeathText", "Fonts/Death_Text"),
    ("CombatText0", "Fonts/Combat_Text"),
    ("CombatText1", "Fonts/Combat_Crit"),
];

/// The tag ids that need the item table (8b5, 8d1): the port stops on these, so the reference does not carry them.
const BLOCKED_ITEM_TAGS: [&str; 4] = ["i_ok", "i_last", "i_opts", "i_x2"];

const PULSES: [u8; 4] = [0, 1, 128, 255];

struct Fixture {
    tags: Vec<(String, String)>,
    scales: Vec<f32>,
    widths: Vec<f32>,
}

/// The fixture rows the chat check reads: `tag` (id and raw text, no escapes, as the probe's `TextArg(raw, false)`),
/// `scale` and `lwidth`. The other rows belong to the font and wrap checks.
fn parse_fixture(spec: &str) -> Fixture {
    let mut fx = Fixture { tags: Vec::new(), scales: Vec::new(), widths: Vec::new() };
    for raw in spec.lines() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        match f[0] {
            "tag" => fx.tags.push((f[1].to_string(), f[2].to_string())),
            "scale" => fx.scales.push(f[1].parse().unwrap()),
            "lwidth" => fx.widths.push(f[1].parse().unwrap()),
            _ => {}
        }
    }
    fx
}

fn rgba(c: [u8; 4]) -> String {
    format!("{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])
}

fn bits(f: f32) -> String {
    format!("{:08x}", f.to_bits())
}

/// `parse` and the snippets of one tag (the pulse lines first, then the snippet lines at pulse 0), as the probe prints them.
fn parse_lines(id: &str, text: &str, out: &mut Vec<String>) -> Result<(), ChatError> {
    let snippets = parse_message(text.encode_utf16().collect::<Vec<u16>>().as_slice(), WHITE)?;
    out.push(format!("parse {} {}", id, snippets.len()));
    for pulse in PULSES {
        for (k, s) in snippets.iter().enumerate() {
            out.push(format!("wave {} {} {} {}", id, k, pulse, rgba(s.visible_color(pulse))));
        }
    }
    for (k, s) in snippets.iter().enumerate() {
        out.push(format!(
            "snip {} {} {} {} {} {} {} {} {} {}",
            id,
            k,
            s.class_name(),
            esc(&s.text),
            rgba(s.color),
            flag(s.check_for_hover),
            flag(s.delete_whole),
            flag(s.use_raw_color),
            esc(&s.text_original),
            rgba(s.visible_color(0))
        ));
    }
    Ok(())
}

fn flag(b: bool) -> u8 {
    b as u8
}

/// The layout lines of one tag in one font at one scale and width, as the probe prints them.
fn layout_lines(label: &str, id: &str, font: &Font, snippets: &[Snippet], scale: f32, width: f32, out: &mut Vec<String>) {
    let placed: Vec<Positioned> = layout_snippets(font, snippets, [scale, scale], width, false);
    let size = string_size(&placed);
    out.push(format!("layout {} {} {} {} {} {} {}", label, id, bits(scale), bits(width), placed.len(), bits(size[0]), bits(size[1])));
    for (k, p) in placed.iter().enumerate() {
        out.push(format!(
            "lpos {} {} {} {} {} {} {} {} {} {} {} {} {}",
            label,
            id,
            bits(scale),
            bits(width),
            k,
            p.orig_index,
            p.line,
            bits(p.position[0]),
            bits(p.position[1]),
            bits(p.size[0]),
            bits(p.size[1]),
            p.snippet.class_name(),
            esc(&p.snippet.text)
        ));
    }
}

fn load_fonts() -> Option<Vec<(&'static str, Font)>> {
    let root = match AssetRoot::find() {
        Ok(r) => r,
        Err(e) => {
            if std::env::var("TRS_REQUIRE_GPU").as_deref() == Ok("1") {
                panic!("the chat check needs the game's install: {e}");
            }
            eprintln!("text_chat: skipped (no install: {e})");
            return None;
        }
    };
    Some(
        FONTS
            .iter()
            .map(|&(label, path)| {
                let bytes = root.read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
                (label, Font::from_xnb(&bytes).unwrap_or_else(|e| panic!("{path}: {e}")))
            })
            .collect(),
    )
}

/// The port's chat lines in the probe's order: every tag's parse, waves and snippets, then every tag's layouts.
fn dump(fonts: &[(&str, Font)], fx: &Fixture) -> Vec<String> {
    let mut out = Vec::new();
    let mut parsed: Vec<(&str, Vec<Snippet>)> = Vec::new();
    for (id, text) in &fx.tags {
        if BLOCKED_ITEM_TAGS.contains(&id.as_str()) {
            continue;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let snippets = parse_message(&units, WHITE).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        parse_lines(id, text, &mut out).unwrap();
        parsed.push((id.as_str(), snippets));
    }
    for (id, snippets) in &parsed {
        for (label, font) in fonts {
            for &scale in &fx.scales {
                for &width in &fx.widths {
                    layout_lines(label, id, font, snippets, scale, width, &mut out);
                }
            }
        }
    }
    out
}

/// Every chat line of the port equals the vanilla line: the same count, and the first difference is reported.
#[test]
fn tags_and_layout_equal_vanilla() {
    let Some(fonts) = load_fonts() else { return };
    let fx = parse_fixture(SPEC);
    let got = dump(&fonts, &fx);
    let want: Vec<&str> = VANILLA.lines().collect();
    assert_eq!(got.len(), want.len(), "line count: port {} vanilla {}", got.len(), want.len());
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        assert_eq!(g, w, "line {} differs", i + 1);
    }
}

/// The reference's line count per kind (34 tags parsed, 40 snippets, 160 wave lines, 2040 layouts, 2728 positions).
#[test]
fn reference_has_all_rows() {
    let count = |p: &str| VANILLA.lines().filter(|l| l.starts_with(p)).count();
    assert_eq!(count("parse "), 34);
    assert_eq!(count("snip "), 40);
    assert_eq!(count("wave "), 160);
    assert_eq!(count("layout "), 2040);
    assert_eq!(count("lpos "), 2728);
}

/// The item tags with a real item id are item snippets with their options (8e2b; the box and the name are `chat_item`'s); the
/// other item ids are text.
#[test]
fn real_item_tags_are_item_snippets() {
    let fx = parse_fixture(SPEC);
    for id in BLOCKED_ITEM_TAGS {
        let text = fx.tags.iter().find(|(i, _)| i == id).map(|(_, t)| t.clone()).expect(id);
        let units: Vec<u16> = text.encode_utf16().collect();
        let snippets = parse_message(&units, WHITE).unwrap_or_else(|e| panic!("{id}: {e:?}"));
        assert!(snippets.iter().any(|s| matches!(s.kind, Kind::Item { .. }) && s.item.is_some()), "{id} is an item snippet");
    }
    let plain = |t: &str| parse_message(&t.encode_utf16().collect::<Vec<u16>>(), WHITE).unwrap();
    assert_eq!(plain("[i:0]")[0].class_name(), "TextSnippet");
    assert_eq!(plain("[i:6196]")[0].text, "6196".encode_utf16().collect::<Vec<u16>>());
}

/// The tag grammar: a backslash before `[` or `]` escapes it, an empty options or text is not a tag, and the wave of a
/// colour is the colour lerped to black by the pulse.
#[test]
fn tag_grammar_and_wave_colour() {
    let p = |t: &str| parse_message(&t.encode_utf16().collect::<Vec<u16>>(), WHITE).unwrap();
    assert_eq!(p("[c/:x]").len(), 1);
    assert_eq!(p("[c/:x]")[0].class_name(), "TextSnippet");
    assert_eq!(p("[c/:x]")[0].text, "[c/:x]".encode_utf16().collect::<Vec<u16>>());
    assert_eq!(p("a\\[c/FF0000:b]")[0].text, "a\\[c/FF0000:b]".encode_utf16().collect::<Vec<u16>>());
    assert_eq!(wave_color([255, 0, 0, 255], 128), [128, 0, 0, 128]);
    assert_eq!(wave_color([255, 0, 0, 255], 255), [255, 0, 0, 255]);
}
