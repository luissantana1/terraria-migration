//! The text draw check (plan 70, 8b4 slice 4): the cases of `csharp/spike/headless/ui_text_draw_fixtures.tsv` (the file the vanilla
//! probe reads, `UiLayoutProbe.cs`, `UI_TEXT_DRAW_SPEC`) drawn with the port's `textdraw` functions into a `UiBatch`, and the batch's
//! calls compared line for line with the vanilla record (`tests/data/text_draw_vanilla_draws.txt`, made by `tools/ui-widget-check.py
//! draws` from two equal vanilla runs with DRAW_RECORD_GLYPHS=1): per call the text row (font, text, position, colour, rotation,
//! origin, scale, effects, depth), each glyph draw (page, rectangle, position), the texture draws of glyph tags, and per `Begin`
//! the blend, sampler, scissor and matrix. The values the functions return (a measure, a hovered snippet) are in
//! `text_draw_vanilla_ret.txt`.
//!
//! The pulse (`Main.mouseTextColor`), the mouse and the glyph clock (`Main.GlobalTimeWrappedHourly`) are inputs of each case.
//! Needs the game's install (the fonts); skipped without it unless `TRS_REQUIRE_GPU=1`.

mod common;

use trs_render::ui::{Affine2, UiBatch};
use trs_render::{Blend, SpriteSampler};
use trs_ui::chat::{parse_message, WHITE};
use trs_ui::draw::Assets;
use trs_ui::textdraw::{self, FontId, TextFonts, TextInput};

const SPEC: &str = include_str!("../../../../csharp/spike/headless/ui_text_draw_fixtures.tsv");
const TEXTURES: &str = include_str!("data/text_draw_textures.txt");
const VANILLA_DRAWS: &str = include_str!("data/text_draw_vanilla_draws.txt");
const VANILLA_RET: &str = include_str!("data/text_draw_vanilla_ret.txt");

struct Case {
    id: String,
    func: String,
    font: FontId,
    text: String,
    kv: Vec<(String, String)>,
}

impl Case {
    fn get(&self, key: &str) -> Option<&str> {
        self.kv.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    fn float(&self, key: &str, default: f32) -> f32 {
        self.get(key).map_or(default, |v| v.parse().unwrap())
    }

    fn nums(&self, key: &str, default: &[f32]) -> Vec<f32> {
        self.get(key).map_or(default.to_vec(), |v| v.split('/').map(|x| x.parse().unwrap()).collect())
    }

    fn color(&self, key: &str, default: [u8; 4]) -> [u8; 4] {
        self.get(key).map_or(default, |v| {
            let c: Vec<u8> = v.split('/').map(|x| x.parse().unwrap()).collect();
            [c[0], c[1], c[2], c[3]]
        })
    }
}

fn fixture_text(raw: &str) -> String {
    if raw == "empty" {
        return String::new();
    }
    raw.replace("\\n", "\n").replace("\\r", "\r").replace("\\t", "\t")
}

fn parse_cases() -> Vec<Case> {
    let mut out = Vec::new();
    for raw in SPEC.lines() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        if f[0] != "draw" {
            continue;
        }
        out.push(Case {
            id: f[1].to_string(),
            func: f[2].to_string(),
            font: FontId::from_name(f[3]).unwrap(),
            text: fixture_text(f[4]),
            kv: f[5..].iter().map(|kv| { let (k, v) = kv.split_once('=').unwrap(); (k.to_string(), v.to_string()) }).collect(),
        });
    }
    out
}

fn assets() -> Assets {
    let mut a = Assets::new();
    for line in TEXTURES.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        assert_eq!(f[0], "tex");
        a.add(f[1], f[2].parse().unwrap(), f[3].parse().unwrap());
    }
    a
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn bits(v: [f32; 2]) -> String {
    format!("{:08x},{:08x}", v[0].to_bits(), v[1].to_bits())
}

/// Runs every case: the draw lines and the `ret` lines, as the probe writes them.
fn run_all(fonts: &TextFonts, assets: &Assets) -> (Vec<String>, Vec<String>) {
    let mut draws = Vec::new();
    let mut rets = Vec::new();
    let mut pending = Vec::new();
    for c in parse_cases() {
        let scale = c.float("scale", 1.0);
        let anchor = c.nums("anchor", &[0.0, 0.0]);
        let width = c.float("width", -1.0);
        let color = c.color("color", [255, 255, 255, 255]);
        let border = c.color("border", [0, 0, 0, 255]);
        let spread = c.float("spread", 2.0);
        let ignore = c.get("ignore") == Some("1");
        let mouse = c.nums("mouse", &[-1.0, -1.0]);
        let input = TextInput {
            pulse: c.get("pulse").map_or(0, |v| v.parse().unwrap()),
            mouse: [(mouse[0] as i32) as f32, (mouse[1] as i32) as f32],
            glyph_time: c.get("gtime").map_or(0.1, |v| v.parse().unwrap()),
        };
        let pt = c.get("state") == Some("pt");
        let pos = [40.25f32, 30.5];
        let id = c.font;
        let t = units(&c.text);
        let m = textdraw::measure(fonts, id, &t);
        let origin = [anchor[0] * m[0], anchor[1] * m[1]];
        let sc2 = [scale, scale];
        let mut batch = UiBatch::new();
        let sampler = if pt { SpriteSampler::Point } else { SpriteSampler::Linear };
        batch.begin(Blend::Alpha, sampler, Some(Affine2::IDENTITY)).unwrap();
        let mut ret = String::new();
        match c.func.as_str() {
            "border" => {
                textdraw::draw_border_string(&mut batch, fonts, &c.text, pos, color, scale, anchor[0], anchor[1], -1, &input).unwrap().unwrap();
            }
            "borderm" => {
                let (r, v) = textdraw::draw_border_string_measured(&mut batch, fonts, &c.text, pos, color, scale, anchor[0], anchor[1], -1, &input).unwrap();
                r.unwrap();
                ret = bits(v);
            }
            "big" => ret = bits(textdraw::draw_border_string_big(&mut batch, fonts, &c.text, pos, color, scale, anchor[0], anchor[1]).unwrap()),
            "fourway" => textdraw::draw_border_string_four_way(&mut batch, fonts, id, &t, pos[0], pos[1], color, border, origin, scale).unwrap(),
            "cws" => {
                textdraw::draw_with_shadow(&mut batch, fonts, id, &t, pos, color, 0.0, origin, sc2, width, spread, &input).unwrap().unwrap();
            }
            "ccs" => ret = bits(textdraw::draw_colored_string(&mut batch, fonts, id, &t, pos, color, 0.0, origin, sc2, width, ignore).unwrap()),
            "ccshadow" => textdraw::draw_colored_string_shadow(&mut batch, fonts, id, &t, pos, color, 0.0, origin, sc2, width, spread).unwrap(),
            "snip" => {
                let sn = parse_message(&t, WHITE).unwrap();
                let h = textdraw::draw_text_snippets(&mut batch, fonts, id, &sn, pos, color, 0.0, origin, sc2, width, ignore, &input).unwrap();
                ret = format!("hover {h}");
            }
            "snipshadow" => {
                let sn = parse_message(&t, WHITE).unwrap();
                let laid = textdraw::layout(fonts, id, &sn, sc2, width);
                textdraw::draw_snippets_shadow(&mut batch, fonts, id, &laid, pos, color, 0.0, origin, sc2, spread, &input).unwrap();
            }
            "snipws" => {
                let sn = parse_message(&t, WHITE).unwrap();
                let h = textdraw::draw_text_snippets_with_shadow(&mut batch, fonts, id, &sn, pos, 0.0, origin, sc2, width, spread, &input).unwrap();
                ret = format!("hover {h}");
            }
            "snipwsc" => {
                let sn = parse_message(&t, WHITE).unwrap();
                let h = textdraw::draw_text_snippets_with_shadow_color(&mut batch, fonts, id, &sn, pos, color, 0.0, origin, sc2, width, spread, &input).unwrap();
                ret = format!("hover {h}");
            }
            other => panic!("unknown func {other}"),
        }
        batch.end().unwrap();
        common::draw_lines(&batch, assets, &c.id, &mut draws, &mut pending);
        rets.push(format!("ret {} {}", c.id, ret));
    }
    (draws, rets)
}

fn first_diff(name: &str, got: &[String], want: &str) {
    let want: Vec<&str> = want.lines().collect();
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        assert_eq!(g, w, "{name}: line {} differs", i + 1);
    }
    assert_eq!(got.len(), want.len(), "{name}: line counts differ");
}

#[test]
fn text_draw_calls_equal_vanilla() {
    let mut assets = assets();
    let Some(fonts) = common::load_text_fonts(&mut assets, "text_draw") else { return };
    let (draws, rets) = run_all(&fonts, &assets);
    first_diff("draws", &draws, VANILLA_DRAWS);
    first_diff("ret", &rets, VANILLA_RET);
}

/// The reference holds every case, and the cases cover what the slice lists: all five fonts, the four scales, a wrapped
/// width, colour tags, glyph tags (with glyph 25 at both clock frames) and every draw function.
#[test]
fn reference_covers_the_slice() {
    let cases = parse_cases();
    let marks = VANILLA_DRAWS.lines().filter(|l| l.starts_with("# ")).count();
    assert_eq!(marks, cases.len());
    for f in ["ItemStack", "MouseText", "DeathText", "CombatText0", "CombatText1"] {
        assert!(cases.iter().any(|c| c.font.name() == f), "font {f}");
    }
    for s in ["0.5", "0.75", "1", "1.5"] {
        assert!(cases.iter().any(|c| c.get("scale") == Some(s)), "scale {s}");
    }
    for func in ["border", "borderm", "big", "fourway", "cws", "ccs", "ccshadow", "snip", "snipshadow", "snipws", "snipwsc"] {
        assert!(cases.iter().any(|c| c.func == func), "func {func}");
    }
    assert!(cases.iter().any(|c| c.get("gtime") == Some("0.1")) && cases.iter().any(|c| c.get("gtime") == Some("0.45")));
}
