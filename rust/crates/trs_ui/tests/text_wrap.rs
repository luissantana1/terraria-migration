//! The word wrap check (plan 70, 8b4 slice 2): `trs_ui::fonts` against vanilla's `CreateWrappedText` (both overloads) and
//! `Utils.WordwrapString` on the fixture strings. The reference `tests/data/text_vanilla_wrap.txt` is the probe's `wrap`,
//! `wrapscaled`, `wordwrap` and `wline` lines (`UiLayoutProbe.cs`, `UI_TEXT_SPEC`), two equal vanilla runs. Same font files and
//! the same skip rule as `text_font.rs` (no install: skipped, or a failure under `TRS_REQUIRE_GPU=1`).

use trs_assets::{AssetRoot, Font};
use trs_ui::fonts::{breaks_between_most_glyphs, create_wrapped_text, create_wrapped_text_scaled, esc, wordwrap_string};

const SPEC: &str = include_str!("../../../../csharp/spike/headless/ui_text_fixtures.tsv");
const VANILLA: &str = include_str!("data/text_vanilla_wrap.txt");

const FONTS: [(&str, &str); 5] = [
    ("ItemStack", "Fonts/Item_Stack"),
    ("MouseText", "Fonts/Mouse_Text"),
    ("DeathText", "Fonts/Death_Text"),
    ("CombatText0", "Fonts/Combat_Text"),
    ("CombatText1", "Fonts/Combat_Crit"),
];

/// The LCID the probe printed for each culture name (`CultureInfo(name).LCID`).
fn lcid_of(name: &str) -> i32 {
    match name {
        "en-US" => 1033,
        "zh-Hans" => 4,
        "zh-Hant" => 31748,
        other => panic!("culture {other} has no probe LCID here"),
    }
}

fn fixture_text(raw: &str) -> String {
    if raw == "empty" {
        return String::new();
    }
    raw.replace("\\n", "\n").replace("\\r", "\r").replace("\\t", "\t")
}

struct Fixture {
    strings: Vec<(String, String)>,
    scales: Vec<f32>,
    widths: Vec<f32>,
    firsts: Vec<f32>,
    cultures: Vec<String>,
}

fn parse_fixture(spec: &str) -> Fixture {
    let mut fx = Fixture { strings: Vec::new(), scales: Vec::new(), widths: Vec::new(), firsts: Vec::new(), cultures: Vec::new() };
    for raw in spec.lines() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        match f[0] {
            "string" => fx.strings.push((f[1].to_string(), fixture_text(f[2]))),
            "scale" => fx.scales.push(f[1].parse().unwrap()),
            "culture" => fx.cultures.push(f[1].to_string()),
            "width" => fx.widths.push(f[1].parse().unwrap()),
            "first" => fx.firsts.push(f[1].parse().unwrap()),
            "origin" | "tag" | "lwidth" => {}
            other => panic!("unknown fixture row {other}"),
        }
    }
    fx
}

/// The port's wrap dump in the probe's line format (without the prefix), in the probe's loop order.
fn dump(fonts: &[(&str, Font)], fx: &Fixture) -> Vec<String> {
    let mut out = Vec::new();
    for (id, text) in &fx.strings {
        let units: Vec<u16> = text.encode_utf16().collect();
        for (label, f) in fonts {
            for cn in &fx.cultures {
                let lcid = lcid_of(cn);
                let brk = breaks_between_most_glyphs(lcid);
                for &w in &fx.widths {
                    for &first in &fx.firsts {
                        let r = create_wrapped_text(f, &units, w, first, brk);
                        out.push(format!("wrap {label} {id} {cn} {lcid} {:08x} {:08x} {}", w.to_bits(), first.to_bits(), esc(&r)));
                    }
                }
            }
            for &sc in &fx.scales {
                for &w in &fx.widths {
                    for &first in &fx.firsts {
                        let r = create_wrapped_text_scaled(f, &units, sc, w, first, breaks_between_most_glyphs(lcid_of("en-US")));
                        out.push(format!("wrapscaled {label} {id} {:08x} {:08x} {:08x} {}", sc.to_bits(), w.to_bits(), first.to_bits(), esc(&r)));
                    }
                }
            }
            for &w in &fx.widths {
                let (lines, amount) = wordwrap_string(f, &units, w as i32, 10, breaks_between_most_glyphs(lcid_of("en-US")));
                out.push(format!("wordwrap {label} {id} {} {amount}", w as i32));
                for (k, line) in lines.iter().enumerate() {
                    let text = match line {
                        Some(u) => esc(u),
                        None => "null".to_string(),
                    };
                    out.push(format!("wline {label} {id} {} {k} {text}", w as i32));
                }
            }
        }
    }
    out
}

fn load_fonts() -> Option<Vec<(&'static str, Font)>> {
    let root = match AssetRoot::find() {
        Ok(r) => r,
        Err(e) => {
            if std::env::var("TRS_REQUIRE_GPU").as_deref() == Ok("1") {
                panic!("the word wrap check needs the game's install: {e}");
            }
            eprintln!("text_wrap: skipped (no install: {e})");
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

/// Every wrap line of the port equals the vanilla line: the count, then the first difference.
#[test]
fn wrapped_text_and_wordwrap_equal_vanilla() {
    let Some(fonts) = load_fonts() else { return };
    let fx = parse_fixture(SPEC);
    let ours = dump(&fonts, &fx);
    let vanilla: Vec<&str> = VANILLA.lines().collect();
    assert_eq!(ours.len(), vanilla.len(), "line count: port {} vanilla {}", ours.len(), vanilla.len());
    for (i, (a, b)) in ours.iter().zip(vanilla.iter()).enumerate() {
        assert_eq!(a.as_str(), *b, "first difference at line {}", i + 1);
    }
}

/// The culture rule by LCID: the two Chinese cultures break between most glyphs, the others do not.
#[test]
fn culture_rule_by_lcid() {
    assert!(breaks_between_most_glyphs(4));
    assert!(breaks_between_most_glyphs(31748));
    assert!(!breaks_between_most_glyphs(1033));
    assert!(!breaks_between_most_glyphs(2052));
}
