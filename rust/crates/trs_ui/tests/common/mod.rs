//! Shared by the widget and text draw checks (plan 70, 8b3a and 8b4): the canonical draw lines of a `UiBatch`
//! (`tools/ui-widget-check.py draws` writes the same format from the vanilla record) and the fonts of the install.

#![allow(dead_code)]

use std::rc::Rc;

use trs_assets::{AssetRoot, Font};
use trs_render::ui::{Affine2, BatchBegin, Dst, UiBatch, UiCall};
use trs_render::{Blend, SpriteSampler};
use trs_ui::draw::Assets;
use trs_ui::textdraw::{FontEntry, TextFonts};

pub fn f(x: f32) -> String {
    format!("{:08x}", x.to_bits())
}

pub fn f2(v: [f32; 2]) -> String {
    format!("{},{}", f(v[0]), f(v[1]))
}

pub fn blend_name(b: Blend) -> &'static str {
    match b {
        Blend::Alpha => "alpha",
        Blend::Additive => "additive",
        Blend::ReverseSubtract => "multiply",
    }
}

pub fn sampler_name(s: SpriteSampler) -> &'static str {
    match s {
        SpriteSampler::Point => "Point/Clamp",
        SpriteSampler::Linear => "Linear/Clamp",
        SpriteSampler::Anisotropic => "Anisotropic/Clamp",
    }
}

pub fn matrix_text(m: Option<Affine2>) -> String {
    match m {
        None => "-".to_string(),
        Some(m) => format!("{},{},{},{},{},{}", f(m.a), f(m.b), f(m.c), f(m.d), f(m.tx), f(m.ty)),
    }
}

pub fn rect_text(r: Option<[i32; 4]>) -> String {
    match r {
        None => "-".to_string(),
        Some(r) => format!("{},{},{},{}", r[0], r[1], r[2], r[3]),
    }
}

/// The begin line of a batch (`B ...`).
pub fn begin_line(b: &BatchBegin) -> String {
    format!(
        "B {} {} {} {} {}",
        blend_name(b.blend),
        sampler_name(b.sampler),
        if b.scissor.is_some() { 1 } else { 0 },
        rect_text(b.scissor),
        matrix_text(b.matrix)
    )
}

/// A text for a line: backslash, newline, carriage return and tab escaped (the probe's `Esc`).
pub fn esc(t: &str) -> String {
    t.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

fn color_text(c: [u8; 4]) -> String {
    format!("{},{},{},{}", c[0], c[1], c[2], c[3])
}

/// A frame's lines. A begin is written before the first call that follows it in the record, across frames (`pending`), as
/// `tools/ui-widget-check.py` writes them: a begin after the last call of the record is never written.
pub fn draw_lines(batch: &UiBatch, assets: &Assets, label: &str, out: &mut Vec<String>, pending: &mut Vec<String>) {
    out.push(format!("# {label}"));
    let begins = batch.begins();
    let mut bi = 0;
    for (ci, call) in batch.calls().iter().enumerate() {
        while bi < begins.len() && begins[bi].call_index <= ci {
            pending.push(begin_line(&begins[bi]));
            bi += 1;
        }
        out.append(pending);
        match call {
            UiCall::Texture { texture, tex_size, src, dst, color, rot, origin, scale, fx, depth, blend, sampler, clip, drawn } => {
                let dst_text = match dst {
                    Dst::Pos(p) => format!("P{}", f2(*p)),
                    Dst::Rect(r) => format!("R{},{},{},{}", r[0], r[1], r[2], r[3]),
                };
                out.push(format!(
                    "T {} {}x{} {} {} {} {} {} {} {} {} {} {} {} {}",
                    assets.name(*texture),
                    tex_size[0],
                    tex_size[1],
                    rect_text(*src),
                    dst_text,
                    color_text(*color),
                    f(*rot),
                    f2(*origin),
                    f2(*scale),
                    fx,
                    f(*depth),
                    blend_name(*blend),
                    sampler_name(*sampler),
                    rect_text(*clip),
                    if *drawn { 1 } else { 0 },
                ));
            }
            UiCall::Text { font, text, pos, color, rot, origin, scale, fx, depth, blend, sampler, clip, glyphs } => {
                out.push(format!(
                    "X {} {} P{} {} {} {} {} {} {} {} {} {}",
                    font,
                    esc(text),
                    f2(*pos),
                    color_text(*color),
                    f(*rot),
                    f2(*origin),
                    f2(*scale),
                    fx,
                    f(*depth),
                    blend_name(*blend),
                    sampler_name(*sampler),
                    rect_text(*clip),
                ));
                for g in glyphs {
                    out.push(format!(
                        "G {} {}x{} {} P{} {} {} {} {} {} {} {} {} {} {}",
                        font,
                        g.tex_size[0],
                        g.tex_size[1],
                        rect_text(Some(g.src)),
                        f2(g.pos),
                        color_text(*color),
                        f(0.0),
                        f2([0.0, 0.0]),
                        f2(*scale),
                        fx,
                        f(*depth),
                        blend_name(*blend),
                        sampler_name(*sampler),
                        rect_text(*clip),
                        if g.drawn { 1 } else { 0 },
                    ));
                }
            }
        }
    }
    while bi < begins.len() {
        pending.push(begin_line(&begins[bi]));
        bi += 1;
    }
}

/// The probe's five fonts in `FontId` order, by their asset paths.
pub const FONT_FILES: [(&str, &str); 5] = [
    ("ItemStack", "Fonts/Item_Stack"),
    ("MouseText", "Fonts/Mouse_Text"),
    ("DeathText", "Fonts/Death_Text"),
    ("CombatText0", "Fonts/Combat_Text"),
    ("CombatText1", "Fonts/Combat_Crit"),
];

/// The fonts of the install, their pages added to `assets` as `Font/<label>/<page>`, and the glyph texture
/// (`Images/UI/Glyphs_0`, which the caller's texture table must hold). `None` when there is no install and the gate flag is unset.
pub fn load_text_fonts(assets: &mut Assets, test: &str) -> Option<Rc<TextFonts>> {
    let root = match AssetRoot::find() {
        Ok(r) => r,
        Err(e) => {
            if std::env::var("TRS_REQUIRE_GPU").as_deref() == Ok("1") {
                panic!("{test} needs the game's install: {e}");
            }
            eprintln!("{test}: skipped (no install: {e})");
            return None;
        }
    };
    let mut entries = Vec::new();
    for (label, path) in FONT_FILES {
        let bytes = root.read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let font = Font::from_xnb(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
        let pages = font
            .pages
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let tex = assets.add(&format!("Font/{label}/{i}"), t.width, t.height);
                (tex.id, tex.size)
            })
            .collect();
        entries.push(FontEntry { font, pages });
    }
    let fonts = TextFonts::new(entries, assets.get("Images/UI/Glyphs_0"), false);
    assets.set_fonts(fonts.clone());
    Some(fonts)
}
