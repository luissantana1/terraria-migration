//! The font check (plan 70, 8b4 slice 1): `trs_assets::Font` against vanilla's `DynamicSpriteFont` (ReLogic) on the fixture
//! strings of `csharp/spike/headless/ui_text_fixtures.tsv`. The reference `tests/data/text_vanilla_font.txt` is the probe's
//! `[ui-text]` output (`UiLayoutProbe.cs`, `UI_TEXT_SPEC`) without the culture line, made by two equal vanilla runs.
//!
//! The port writes the same lines from the five fonts in the install (`Fonts/*.xnb`): `font` (spacing, line spacing, default
//! character), `measure` (`MeasureString` of the raw text), and for each scale and origin anchor `run` (the origin, anchor times
//! the measure) and one `glyph` line per glyph (the page size, the source rectangle, the drawn position as f32 bits). The
//! drawn positions are `Font::draw_positions`, the operation order of `InternalDrawFast`.
//!
//! Needs the game's install (`AssetRoot::find`). Without it the test is skipped, unless `TRS_REQUIRE_GPU=1` (the gate's flag)
//! is set, in which case it fails.

use trs_assets::{AssetRoot, Font, Placed};

const SPEC: &str = include_str!("../../../../csharp/spike/headless/ui_text_fixtures.tsv");
const VANILLA: &str = include_str!("data/text_vanilla_font.txt");

/// The probe's five fonts, by its label, and their asset paths.
const FONTS: [(&str, &str); 5] = [
    ("ItemStack", "Fonts/Item_Stack"),
    ("MouseText", "Fonts/Mouse_Text"),
    ("DeathText", "Fonts/Death_Text"),
    ("CombatText0", "Fonts/Combat_Text"),
    ("CombatText1", "Fonts/Combat_Crit"),
];

/// The fixture's text column as the probe reads it (`TextArg`): `empty`, and the escapes `\n`, `\r` and `\t`.
pub fn fixture_text(raw: &str) -> String {
    if raw == "empty" {
        return String::new();
    }
    raw.replace("\\n", "\n").replace("\\r", "\r").replace("\\t", "\t")
}

/// The fixture rows: the strings (id, text), the scales and the origin anchors.
pub struct Fixture {
    pub strings: Vec<(String, String)>,
    pub scales: Vec<f32>,
    pub anchors: Vec<[f32; 2]>,
}

pub fn parse_fixture(spec: &str) -> Fixture {
    let mut fx = Fixture { strings: Vec::new(), scales: Vec::new(), anchors: Vec::new() };
    for raw in spec.lines() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        match f[0] {
            "string" => fx.strings.push((f[1].to_string(), fixture_text(f[2]))),
            "scale" => fx.scales.push(f[1].parse().unwrap()),
            "origin" => {
                let p: Vec<&str> = f[1].split(',').collect();
                fx.anchors.push([p[0].parse().unwrap(), p[1].parse().unwrap()]);
            }
            // The wrap rows belong to text_wrap.rs, the tag and layout rows to text_chat.rs.
            "culture" | "width" | "first" | "tag" | "lwidth" => {}
            other => panic!("unknown fixture row {other}"),
        }
    }
    fx
}

/// The port's dump in the probe's line format (without the `[ui-text] ` prefix).
pub fn dump(fonts: &[(&str, Font)], fx: &Fixture) -> Vec<String> {
    let mut out = Vec::new();
    for (label, f) in fonts {
        out.push(format!("font {label} {} {:08x} {}", f.line_spacing, f.spacing.to_bits(), f.default_char as u32));
    }
    let pos = [13.375f32, 27.5];
    let mut placed: Vec<Placed> = Vec::new();
    for (id, text) in &fx.strings {
        for (label, f) in fonts {
            let (mw, mh) = f.measure(text);
            out.push(format!("measure {label} {id} {:08x} {:08x}", mw.to_bits(), mh.to_bits()));
            for &sc in &fx.scales {
                for an in &fx.anchors {
                    let scale = [sc, sc];
                    let origin = [an[0] * mw, an[1] * mh];
                    out.push(format!("run {label} {id} {:08x} {:08x},{:08x}", sc.to_bits(), origin[0].to_bits(), origin[1].to_bits()));
                    f.draw_positions(text, pos, origin, scale, &mut placed);
                    for (k, p) in placed.iter().enumerate() {
                        let tex = &f.pages[p.page as usize];
                        let [x, y, w, h] = p.src;
                        out.push(format!(
                            "glyph {k} {}x{} {x},{y},{w},{h} {:08x} {:08x}",
                            tex.width,
                            tex.height,
                            p.x.to_bits(),
                            p.y.to_bits()
                        ));
                    }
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
                panic!("the font check needs the game's install: {e}");
            }
            eprintln!("text_font: skipped (no install: {e})");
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

/// Every line of the port's dump equals the vanilla line: the same count, and the first difference is reported.
#[test]
fn fonts_measure_and_glyph_positions_equal_vanilla() {
    let Some(fonts) = load_fonts() else { return };
    let fx = parse_fixture(SPEC);
    let ours = dump(&fonts, &fx);
    let vanilla: Vec<&str> = VANILLA.lines().collect();
    assert_eq!(ours.len(), vanilla.len(), "line count: port {} vanilla {}", ours.len(), vanilla.len());
    for (i, (a, b)) in ours.iter().zip(vanilla.iter()).enumerate() {
        assert_eq!(a.as_str(), *b, "first difference at line {}", i + 1);
    }
}

/// The fixture's font rows agree with the reference's font lines (a guard on the reference file itself).
#[test]
fn reference_has_all_runs() {
    let fx = parse_fixture(SPEC);
    let runs = VANILLA.lines().filter(|l| l.starts_with("run ")).count();
    assert_eq!(runs, fx.strings.len() * FONTS.len() * fx.scales.len() * fx.anchors.len());
}
