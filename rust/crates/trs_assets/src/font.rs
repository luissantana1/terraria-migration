//! ReLogic's `DynamicSpriteFont`, the format of all five fonts in `Content/Fonts` (XNA's `SpriteFont` is not used).
//!
//! `DynamicSpriteFontReader` reads spacing (f32), line spacing (i32) and the default character, then a page count
//! and per page: a `Texture2D`, the glyph rectangles, the padding rectangles, the characters and the kerning triples
//! (left bearing, width, right bearing), each list as a typed object.
//!
//! [`Font::layout`] and [`Font::measure`] follow `DynamicSpriteFont.InternalDrawFast` and `MeasureString` (ReLogic.dll),
//! so text sizes and glyph positions match vanilla's.

use std::collections::HashMap;

use crate::texture::Texture;
use crate::xnb::{Reader, Xnb};
use crate::AssetError;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glyph {
    pub page: u32,
    /// The glyph's rectangle in its page's texture.
    pub src: [i32; 4],
    /// `padding.x` / `y` offset the image inside its cell; `padding.h` takes part in `measure`.
    pub padding: [i32; 4],
    /// Left side bearing, width and right side bearing.
    pub kerning: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct Font {
    pub pages: Vec<Texture>,
    pub glyphs: HashMap<char, Glyph>,
    pub spacing: f32,
    pub line_spacing: i32,
    pub default_char: char,
}

/// One glyph placed by [`Font::layout`]: page, texture rectangle and top-left position relative to the text origin,
/// in unscaled pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub page: u32,
    pub src: [i32; 4],
    pub x: f32,
    pub y: f32,
}

impl Font {
    pub fn from_xnb(file: &[u8]) -> Result<Self, AssetError> {
        let x = Xnb::parse(file)?;
        let (name, mut r) = x.primary()?;
        if name != "DynamicSpriteFontReader" {
            return Err(AssetError::WrongType { expected: "DynamicSpriteFontReader", found: name.to_string() });
        }
        let spacing = r.f32()?;
        let line_spacing = r.i32()?;
        let default_char = r.char()?;
        let page_count = r.count(1)?;
        let mut pages = Vec::with_capacity(page_count);
        let mut glyphs = HashMap::new();
        for page in 0..page_count {
            expect(&x, &mut r, "Texture2DReader")?;
            pages.push(Texture::read(&mut r)?);
            expect(&x, &mut r, "ListReader`1")?;
            let src = rects(&mut r)?;
            expect(&x, &mut r, "ListReader`1")?;
            let padding = rects(&mut r)?;
            expect(&x, &mut r, "ListReader`1")?;
            let n = r.count(1)?;
            let chars: Vec<char> = (0..n).map(|_| r.char()).collect::<Result<_, _>>()?;
            expect(&x, &mut r, "ListReader`1")?;
            let n = r.count(12)?;
            let kerning: Vec<[f32; 3]> =
                (0..n).map(|_| Ok([r.f32()?, r.f32()?, r.f32()?])).collect::<Result<_, AssetError>>()?;
            if src.len() != chars.len() || padding.len() != chars.len() || kerning.len() != chars.len() {
                return Err(AssetError::Corrupt("font page lists differ in length".into()));
            }
            for (i, &c) in chars.iter().enumerate() {
                glyphs.insert(c, Glyph { page: page as u32, src: src[i], padding: padding[i], kerning: kerning[i] });
            }
        }
        if !glyphs.contains_key(&default_char) {
            return Err(AssetError::Corrupt(format!("default character {default_char:?} has no glyph")));
        }
        Ok(Self { pages, glyphs, spacing, line_spacing, default_char })
    }

    /// The character's glyph, or the default character's (`GetCharacterData`).
    pub fn glyph(&self, c: char) -> &Glyph {
        self.glyphs.get(&c).unwrap_or_else(|| &self.glyphs[&self.default_char])
    }

    /// The glyph of one UTF-16 code unit, as vanilla's `GetCharacterData(char)` takes it: a surrogate half has no glyph of
    /// its own and gets the default character's.
    pub fn glyph_unit(&self, unit: u16) -> &Glyph {
        match char::from_u32(unit as u32) {
            Some(c) => self.glyph(c),
            None => &self.glyphs[&self.default_char],
        }
    }

    /// The kerning triple of a code unit (left bearing, width, right bearing), the `GlyphMetrics` of ReLogic.
    pub fn kerning_unit(&self, unit: u16) -> [f32; 3] {
        self.glyph_unit(unit).kerning
    }

    /// Places `text`'s glyphs (`InternalDrawFast` at scale 1 and origin 0). `\n` starts a new line `line_spacing`
    /// lower; `\r` is skipped. Text is walked in UTF-16 code units, as C# walks a string.
    pub fn layout(&self, text: &str, out: &mut Vec<Placed>) {
        self.draw_positions(text, [0.0, 0.0], [0.0, 0.0], [1.0, 1.0], out);
    }

    /// The glyph positions of `DynamicSpriteFont.InternalDrawFast(text, sb, position, color, origin, scale, depth)` (the
    /// path `DrawString` takes for rotation 0 and no effects), written as the same float operations in the same order:
    /// the origin is taken off the position as `origin * scale`, each glyph advances by `spacing * scale.x` (not after the
    /// first glyph of a line), its left bearing by `kerning.x * scale.x`, and its padding by `padding * scale`. The output
    /// is the sprite's drawn position (`Placed::x`, `y`), absolute, with the glyph's rectangle.
    pub fn draw_positions(&self, text: &str, position: [f32; 2], origin: [f32; 2], scale: [f32; 2], out: &mut Vec<Placed>) {
        let units: Vec<u16> = text.encode_utf16().collect();
        self.draw_positions_units(&units, position, origin, scale, out);
    }

    /// [`Font::draw_positions`] for UTF-16 code units (a C# string as it is, with any lone surrogate).
    pub fn draw_positions_units(&self, units: &[u16], position: [f32; 2], origin: [f32; 2], scale: [f32; 2], out: &mut Vec<Placed>) {
        out.clear();
        let (ox, oy) = (origin[0] * scale[0], origin[1] * scale[1]);
        let (mut px, mut py) = (position[0] - ox, position[1] - oy);
        let line_x = px;
        let mut first = true;
        for &unit in units {
            match unit {
                0x0A => {
                    px = line_x;
                    py += self.line_spacing as f32 * scale[1];
                    first = true;
                    continue;
                }
                0x0D => continue,
                _ => {}
            }
            let g = self.glyph_unit(unit);
            let mut left = g.kerning[0];
            if first {
                left = left.max(0.0);
            } else {
                px += self.spacing * scale[0];
            }
            px += left * scale[0];
            let x = px + g.padding[0] as f32 * scale[0];
            let y = py + g.padding[1] as f32 * scale[1];
            out.push(Placed { page: g.page, src: g.src, x, y });
            px += (g.kerning[1] + g.kerning[2]) * scale[0];
            first = false;
        }
    }

    /// The text's size (`MeasureString`), walked in UTF-16 code units.
    pub fn measure(&self, text: &str) -> (f32, f32) {
        let units: Vec<u16> = text.encode_utf16().collect();
        self.measure_units(&units)
    }

    /// [`Font::measure`] for UTF-16 code units.
    pub fn measure_units(&self, units: &[u16]) -> (f32, f32) {
        if units.is_empty() {
            return (0.0, 0.0);
        }
        let (mut w, mut h) = (0.0f32, self.line_spacing as f32);
        let mut widest = 0.0f32;
        let mut lines = 0;
        let mut right = 0.0f32;
        let mut first = true;
        for &unit in units {
            match unit {
                0x0A => {
                    widest = widest.max(w + right.max(0.0));
                    right = 0.0;
                    w = 0.0;
                    h = self.line_spacing as f32;
                    first = true;
                    lines += 1;
                    continue;
                }
                0x0D => continue,
                _ => {}
            }
            let g = self.glyph_unit(unit);
            let mut left = g.kerning[0];
            if first {
                left = left.max(0.0);
            } else {
                w += self.spacing + right;
            }
            w += left + g.kerning[1];
            right = g.kerning[2];
            h = h.max(g.padding[3] as f32);
            first = false;
        }
        w += right.max(0.0);
        h += (lines * self.line_spacing) as f32;
        (w.max(widest), h)
    }
}

fn expect(x: &Xnb, r: &mut Reader<'_>, reader: &str) -> Result<(), AssetError> {
    let name = x.reader_name(r)?;
    if name != reader {
        return Err(AssetError::Corrupt(format!("expected {reader}, found {name}")));
    }
    Ok(())
}

fn rects(r: &mut Reader<'_>) -> Result<Vec<[i32; 4]>, AssetError> {
    let n = r.count(16)?;
    (0..n).map(|_| Ok([r.i32()?, r.i32()?, r.i32()?, r.i32()?])).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::texture::build_color_object;
    use crate::xnb::build_uncompressed;

    /// A one-page font: 'A' (width 4, bearings 1 and 1, padding y 1) and 'B' (width 3, right bearing -1, padding
    /// height 12), spacing 1, line spacing 10, default 'A'.
    pub(crate) fn tiny_font() -> Vec<u8> {
        let readers = ["DynamicSpriteFontReader", "Texture2DReader", "ListReader`1[[Rectangle]]", "ListReader`1[[Char]]", "ListReader`1[[Vector3]]"];
        let mut o = vec![1];
        o.extend_from_slice(&1f32.to_le_bytes());
        o.extend_from_slice(&10i32.to_le_bytes());
        o.push(b'A');
        o.extend_from_slice(&1i32.to_le_bytes());
        o.push(2);
        o.extend(build_color_object(8, 8, &[255; 256]));
        let list = |o: &mut Vec<u8>, items: &[[i32; 4]]| {
            o.push(3);
            o.extend_from_slice(&(items.len() as i32).to_le_bytes());
            for r in items {
                for v in r {
                    o.extend_from_slice(&v.to_le_bytes());
                }
            }
        };
        list(&mut o, &[[0, 0, 4, 8], [4, 0, 3, 8]]);
        list(&mut o, &[[0, 1, 4, 8], [0, 2, 3, 12]]);
        o.push(4);
        o.extend_from_slice(&2i32.to_le_bytes());
        o.extend_from_slice(b"AB");
        o.push(5);
        o.extend_from_slice(&2i32.to_le_bytes());
        for v in [1f32, 4.0, 1.0, 0.0, 3.0, -1.0] {
            o.extend_from_slice(&v.to_le_bytes());
        }
        build_uncompressed(&readers, &o)
    }

    #[test]
    fn reads_lays_out_and_measures() {
        let f = Font::from_xnb(&tiny_font()).unwrap();
        assert_eq!((f.pages.len(), f.glyphs.len(), f.line_spacing, f.default_char), (1, 2, 10, 'A'));
        let mut out = Vec::new();
        // A: x = 1 (left bearing), advance 4 + 1 → 6. B: 6 + spacing 1 + 0 = 7, advance 3 - 1 → 9.
        f.layout("AB", &mut out);
        assert_eq!(out[0], Placed { page: 0, src: [0, 0, 4, 8], x: 1.0, y: 1.0 });
        assert_eq!(out[1], Placed { page: 0, src: [4, 0, 3, 8], x: 7.0, y: 2.0 });
        // Measure: A → 1 + 4 = 5, right 1; B → 5 + 1 + 1 + 0 + 3 = 10, right -1 (not added). Height max(10, 12).
        assert_eq!(f.measure("AB"), (10.0, 12.0));
        assert_eq!(f.measure(""), (0.0, 0.0));
        // A missing character uses the default; a second line adds line spacing.
        f.layout("Z\nB", &mut out);
        assert_eq!(out[0].src, [0, 0, 4, 8]);
        assert_eq!(out[1].y, 12.0);
        assert_eq!(f.measure("A\nA"), (6.0, 20.0));
    }

    #[test]
    fn truncations_are_errors() {
        let file = tiny_font();
        for n in 0..file.len() {
            assert!(Font::from_xnb(&file[..n]).is_err(), "truncated to {n}");
        }
    }
}
