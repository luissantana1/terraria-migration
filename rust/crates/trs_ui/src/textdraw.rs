//! The draw half of vanilla's text (plan 70, 8b4 slice 4), ported 1:1 from `UI/Chat/ChatManager.cs` and `Utils.cs`:
//! `ChatManager.DrawColorCodedString` (the snippet path and the `sss` string path), `DrawColorCodedStringShadow`,
//! `DrawColorCodedStringWithShadow`, `Utils.DrawBorderString`, `DrawBorderStringMeasured`, `DrawBorderStringBig` and
//! `DrawBorderStringFourWay`, and the glyph tag's own draw (`GlyphTagHandler.GlyphSnippet.UniqueDraw`).
//!
//! A text row is one `DynamicSpriteFontExtensionMethods.DrawString` call, as `UiBatch::text_run` lists it (the row, then the
//! glyph draws of `InternalDrawFast`, the rotation-0 and no-effects path that every UI caller takes: `rotation` is 0 at every
//! call site of these functions, so a non-zero rotation is not supported and stops with a panic rather than guess).
//!
//! The client values the draw reads are inputs (`TextInput`), not state of the port: `Main.mouseTextColor` (the pulse of
//! `GetVisibleColor`, decided 2026-12-08), the mouse (`Main.mouseX`, `mouseY`, for the hovered snippet) and
//! `Main.GlobalTimeWrappedHourly` (the frame of glyph 25; **not decided by the user**: plan 70, 8b4 status).
//!
//! Item snippets and achievement snippets do not exist yet (`chat::ChatError::Blocked`), so only text and glyph snippets draw.
//! `StartsWith("sss")` is culture-sensitive in C#; here it is ordinal, which differs only for text that starts with an
//! ignorable character (a zero-width one) before `sss`.

use std::rc::Rc;

use trs_assets::Font;
use trs_render::ui::{Glyph, UiBatch, UiError};
use trs_render::TextureId;

use crate::chat::{self, multiply_rgba, parse_message, Kind, Positioned, Rgba, Snippet, BLACK, WHITE};
use crate::chat_glyph;
use crate::draw::Tex;
use crate::fonts::split_newlines;

/// The five `FontAssets` fonts the UI draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontId {
    ItemStack = 0,
    MouseText = 1,
    DeathText = 2,
    CombatText0 = 3,
    CombatText1 = 4,
}

impl FontId {
    /// The `FontAssets` field name, as the recorder names the font.
    pub fn name(self) -> &'static str {
        match self {
            FontId::ItemStack => "ItemStack",
            FontId::MouseText => "MouseText",
            FontId::DeathText => "DeathText",
            FontId::CombatText0 => "CombatText0",
            FontId::CombatText1 => "CombatText1",
        }
    }

    pub fn from_name(name: &str) -> Option<FontId> {
        Some(match name {
            "ItemStack" => FontId::ItemStack,
            "MouseText" => FontId::MouseText,
            "DeathText" => FontId::DeathText,
            "CombatText0" => FontId::CombatText0,
            "CombatText1" => FontId::CombatText1,
            _ => return None,
        })
    }
}

/// One font and the renderer's texture (and size) of each of its pages.
#[derive(Clone, Debug)]
pub struct FontEntry {
    pub font: Font,
    pub pages: Vec<(TextureId, [u32; 2])>,
}

/// The fonts, the glyph texture (`TextureAssets.TextGlyph[0]`) and the culture rule. Shared (`Rc`) by the widgets.
#[derive(Clone, Debug)]
pub struct TextFonts {
    entries: Vec<FontEntry>,
    /// `Images/UI/Glyphs_0`.
    pub glyph_tex: Tex,
    /// `StringReaderWrapExtension.BreaksBetweenMostGlyphs(Language.ActiveCulture)`: the Language module (8b5) gives it; the
    /// probe runs English (false).
    pub break_most: bool,
}

impl TextFonts {
    /// `entries` in `FontId` order.
    pub fn new(entries: Vec<FontEntry>, glyph_tex: Tex, break_most: bool) -> Rc<TextFonts> {
        assert_eq!(entries.len(), 5, "the five FontAssets fonts");
        Rc::new(TextFonts { entries, glyph_tex, break_most })
    }

    pub fn entry(&self, id: FontId) -> &FontEntry {
        &self.entries[id as usize]
    }

    pub fn font(&self, id: FontId) -> &Font {
        &self.entries[id as usize].font
    }
}

/// The client values the text draw reads (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextInput {
    /// `Main.mouseTextColor`.
    pub pulse: u8,
    /// `Main.mouseX`, `Main.mouseY`.
    pub mouse: [f32; 2],
    /// `Main.GlobalTimeWrappedHourly`.
    pub glyph_time: f32,
}

pub const RED: Rgba = [255, 0, 0, 255];
pub const BLUE: Rgba = [0, 0, 255, 255];

/// `ChatManager.ShadowDirections`.
pub const SHADOW_DIRECTIONS: [[f32; 2]; 4] = [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]];

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn v2_add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn v2_mul_s(a: [f32; 2], s: f32) -> [f32; 2] {
    [a[0] * s, a[1] * s]
}

/// `DynamicSpriteFontExtensionMethods.DrawString(spriteBatch, font, text, position, color, 0, origin, scale, None, 0)`: one text
/// row with its glyph draws.
#[allow(clippy::too_many_arguments)]
pub fn draw_string(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, text: &[u16], position: [f32; 2], color: Rgba, origin: [f32; 2], scale: [f32; 2]) -> Result<(), UiError> {
    let entry = fonts.entry(id);
    let mut placed = Vec::new();
    entry.font.draw_positions_units(text, position, origin, scale, &mut placed);
    let glyphs: Vec<Glyph> = placed.iter().map(|p| Glyph { page: p.page, src: p.src, x: p.x, y: p.y }).collect();
    batch.text_run(id.name(), &String::from_utf16_lossy(text), &glyphs, &entry.pages, position, color, origin, scale, 0, 0.0)
}

/// `DrawString(spriteBatch, font, text, position, color, rotation, origin, scale, None, 0)`: one text row turned about `origin` (the
/// combat text of a critical hit is drawn with a rotation). The layout is the font's at scale 1 and origin 0; the batch's `text` applies
/// vanilla's transform (`position + R(rotation) * (scale * (glyph - origin))`, each glyph turned about its own corner).
#[allow(clippy::too_many_arguments)]
pub fn draw_string_rotated(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, text: &[u16], position: [f32; 2], color: Rgba, rotation: f32, origin: [f32; 2], scale: [f32; 2]) -> Result<(), UiError> {
    let entry = fonts.entry(id);
    let mut placed = Vec::new();
    entry.font.draw_positions_units(text, [0.0, 0.0], [0.0, 0.0], [1.0, 1.0], &mut placed);
    let glyphs: Vec<Glyph> = placed.iter().map(|p| Glyph { page: p.page, src: p.src, x: p.x, y: p.y }).collect();
    let pages: Vec<TextureId> = entry.pages.iter().map(|p| p.0).collect();
    batch.text(id.name(), &String::from_utf16_lossy(text), &glyphs, &pages, position, color, rotation, origin, scale, 0, 0.0)
}

/// `DynamicSpriteFont.DrawString` with per-character offsets and colours (plan 72, 10a.7 follow-up item 3e: the popup's effect
/// arrays, `PopupText.charOffsets` and `charColors`). Each glyph is drawn at its placed position plus its offset, in its own colour
/// (`colors[k]`, or `color` when there are none). The offsets are in the glyphs' own units (the placement's pixels); the ReLogic
/// order of the offset and the scale is not checked against vanilla (owed: the recorder compare).
#[allow(clippy::too_many_arguments)]
pub fn draw_string_per_char(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, text: &[u16], position: [f32; 2], color: Rgba, colors: &[Rgba], offsets: &[[f32; 2]], origin: [f32; 2], scale: [f32; 2]) -> Result<(), UiError> {
    let entry = fonts.entry(id);
    let mut placed = Vec::new();
    entry.font.draw_positions_units(text, position, origin, scale, &mut placed);
    for (k, p) in placed.iter().enumerate() {
        let off = offsets.get(k).copied().unwrap_or([0.0, 0.0]);
        let glyph = Glyph { page: p.page, src: p.src, x: p.x + off[0], y: p.y + off[1] };
        let c = colors.get(k).copied().unwrap_or(color);
        let ch = String::from_utf16_lossy(&text[k.min(text.len().saturating_sub(1))..(k + 1).min(text.len())]);
        batch.text_run(id.name(), &ch, &[glyph], &entry.pages, position, c, origin, scale, 0, 0.0)?;
    }
    Ok(())
}

/// `font.MeasureString(text)` (the draw functions use it for anchors and the `sss` string path).
pub fn measure(fonts: &TextFonts, id: FontId, text: &[u16]) -> [f32; 2] {
    let (w, h) = fonts.font(id).measure_units(text);
    [w, h]
}

/// `GlyphTagHandler.GlyphSnippet.UniqueDraw(justCheckingString: false, ...)`: the glyph's frame of `Images/UI/Glyphs_0`
/// (25 columns, 3 rows), drawn at `position` with the colour, unless the colour is black. The style row is the forced style, or
/// the default (-1), which is the automatic row: 0 without Steam (`SocialAPI.Mode` is not Steam; the port has no Steam).
/// Glyph 25 shows frame 17 or 18 by `Main.GlobalTimeWrappedHourly % 0.6` (the clock is an input).
/// `GlyphTagHandler.GlyphsScale` and `GlyphsOffset` (statics in vanilla, swapped in around one draw): the glyph's scale
/// multiplier and its offset from the snippet position (the offset is not scaled). The default (1 and zero) is the ordinary draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphParams {
    pub scale: f32,
    pub offset: [f32; 2],
}

impl Default for GlyphParams {
    fn default() -> Self {
        GlyphParams { scale: 1.0, offset: [0.0, 0.0] }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_glyph(batch: &mut UiBatch, fonts: &TextFonts, index: i32, forced_style: i32, position: [f32; 2], color: Rgba, scale: f32, input: &TextInput, glyph: GlyphParams) -> Result<(), UiError> {
    let scale = scale * glyph.scale; // GlyphsScale
    let position = v2_add(position, glyph.offset); // GlyphsOffset (drawn at position + GlyphsOffset)
    if color == BLACK {
        return Ok(());
    }
    // The row: ForcedStyle, else GlyphStyle (-1 by default), else GetAutoRow() (0 with Steam off); the frame flips for 25 (chat_glyph).
    let auto = chat_glyph::auto_row(false).unwrap_or(0);
    let style = chat_glyph::glyph_row(forced_style, chat_glyph::GLYPH_STYLE, auto);
    let frame_x = chat_glyph::glyph_frame_x(index, input.glyph_time);
    let tex = fonts.glyph_tex;
    let w = tex.size[0] as i32 / 25;
    let h = tex.size[1] as i32 / 3;
    let src = [w * frame_x, h * style, w, h];
    batch.draw_at(tex.id, tex.size, Some(src), position, color, 0.0, [0.0; 2], [scale, scale], 0, 0.0)
}

/// `ChatManager.DrawColorCodedString(spriteBatch, font, IEnumerable<PositionedSnippet>, position, rotation, origin, scale,
/// out hoveredSnippet, colorOverride)`. Returns the hovered snippet (-1 for none). `rotation` must be 0.
#[allow(clippy::too_many_arguments)]
pub fn draw_snippets(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, snippets: &[Positioned], position: [f32; 2], rotation: f32, origin: [f32; 2], scale: [f32; 2], color_override: Option<Rgba>, input: &TextInput) -> Result<i32, UiError> {
    draw_snippets_glyphs(batch, fonts, id, snippets, position, rotation, origin, scale, color_override, input, GlyphParams::default())
}

/// `draw_snippets` with the glyph scale and offset of `GlyphParams` (vanilla's `GlyphsScale` and `GlyphsOffset`).
#[allow(clippy::too_many_arguments)]
pub fn draw_snippets_glyphs(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, snippets: &[Positioned], position: [f32; 2], rotation: f32, origin: [f32; 2], scale: [f32; 2], color_override: Option<Rgba>, input: &TextInput, glyph: GlyphParams) -> Result<i32, UiError> {
    assert!(rotation == 0.0, "text rows with a rotation are not used by the UI (slow InternalDraw path not ported)");
    let mut hovered = -1;
    let vec = input.mouse;
    let scale2 = scale[0].min(scale[1]);
    for p in snippets {
        let vector = v2_add(position, p.position);
        let sn = &p.snippet;
        let color = match color_override {
            Some(c) => c,
            None => sn.visible_color(input.pulse),
        };
        match sn.kind {
            // UniqueDraw returns true for a glyph (it drew itself); the text is not drawn.
            Kind::Glyph { index, forced_style } => draw_glyph(batch, fonts, index, forced_style, vector, color, scale2, input, glyph)?,
            Kind::Text | Kind::Plain => draw_string(batch, fonts, id, &sn.text, vector, color, origin, scale)?,
            // ItemSnippet.UniqueDraw needs the item record (not in this draw): the box is `chat_item::draw_item_snippet`, which the
            // caller runs at this position. Nothing is drawn here (8e2b gap: the caller glue is 8e2g/8e2n).
            Kind::Item { .. } => {}
        }
        let max = v2_add(vector, p.size);
        if sn.check_for_hover && vec[0] >= vector[0] && vec[0] <= max[0] && vec[1] >= vector[1] && vec[1] <= max[1] {
            hovered = p.orig_index as i32;
        }
    }
    Ok(hovered)
}

/// `ChatManager.DrawColorCodedStringShadow(spriteBatch, font, List<PositionedSnippet>, position, shadowColor, rotation, origin,
/// scale, spread)`: the four shadow offsets, each drawn in the shadow colour.
#[allow(clippy::too_many_arguments)]
pub fn draw_snippets_shadow(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, snippets: &[Positioned], position: [f32; 2], shadow_color: Rgba, rotation: f32, origin: [f32; 2], scale: [f32; 2], spread: f32, input: &TextInput) -> Result<(), UiError> {
    for d in SHADOW_DIRECTIONS {
        draw_snippets(batch, fonts, id, snippets, v2_add(position, v2_mul_s(d, spread)), rotation, origin, scale, Some(shadow_color), input)?;
    }
    Ok(())
}

/// The layout every snippet draw starts with (`LayoutSnippets(font, snippets, scale, maxWidth)`).
pub fn layout(fonts: &TextFonts, id: FontId, snippets: &[Snippet], scale: [f32; 2], max_width: f32) -> Vec<Positioned> {
    layout_glyphs(fonts, id, snippets, scale, max_width, GlyphParams::default())
}

/// `layout` with the glyph scale of `GlyphParams` (the measure of a draw that swaps `GlyphsScale`, as vanilla's `GetStringSize`).
pub fn layout_glyphs(fonts: &TextFonts, id: FontId, snippets: &[Snippet], scale: [f32; 2], max_width: f32, glyph: GlyphParams) -> Vec<Positioned> {
    chat::layout_snippets_glyphs(fonts.font(id), snippets, scale, max_width, fonts.break_most, glyph.scale)
}

/// `ChatManager.DrawColorCodedString(spriteBatch, font, IEnumerable<TextSnippet>, position, baseColor, rotation, origin, scale,
/// out hoveredSnippet, maxWidth, ignoreColors)`.
#[allow(clippy::too_many_arguments)]
pub fn draw_text_snippets(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, snippets: &[Snippet], position: [f32; 2], base_color: Rgba, rotation: f32, origin: [f32; 2], scale: [f32; 2], max_width: f32, ignore_colors: bool, input: &TextInput) -> Result<i32, UiError> {
    let laid = layout(fonts, id, snippets, scale, max_width);
    draw_snippets(batch, fonts, id, &laid, position, rotation, origin, scale, if ignore_colors { Some(base_color) } else { None }, input)
}

/// `ChatManager.DrawColorCodedStringWithShadow(spriteBatch, font, TextSnippet[], position, rotation, origin, baseScale,
/// out hovered, maxWidth, spread)`: the shadow in black, then the snippets in their own colours.
#[allow(clippy::too_many_arguments)]
pub fn draw_text_snippets_with_shadow(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, snippets: &[Snippet], position: [f32; 2], rotation: f32, origin: [f32; 2], base_scale: [f32; 2], max_width: f32, spread: f32, input: &TextInput) -> Result<i32, UiError> {
    let laid = layout(fonts, id, snippets, base_scale, max_width);
    draw_snippets_shadow(batch, fonts, id, &laid, position, BLACK, rotation, origin, base_scale, spread, input)?;
    draw_snippets(batch, fonts, id, &laid, position, rotation, origin, base_scale, None, input)
}

/// The same with a colour: the shadow colour is `color.MultiplyRGBA(Color.Black)` and the snippets draw in `color`.
#[allow(clippy::too_many_arguments)]
pub fn draw_text_snippets_with_shadow_color(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, snippets: &[Snippet], position: [f32; 2], color: Rgba, rotation: f32, origin: [f32; 2], base_scale: [f32; 2], max_width: f32, spread: f32, input: &TextInput) -> Result<i32, UiError> {
    let laid = layout(fonts, id, snippets, base_scale, max_width);
    draw_snippets_shadow(batch, fonts, id, &laid, position, multiply_rgba(color, BLACK), rotation, origin, base_scale, spread, input)?;
    draw_snippets(batch, fonts, id, &laid, position, rotation, origin, base_scale, Some(color), input)
}

/// `ChatManager.MayNeedParsing(text)`: a carriage return, or a match of the tag grammar.
pub fn may_need_parsing(text: &[u16]) -> bool {
    text.contains(&(b'\r' as u16)) || chat::has_tag(text)
}

/// `String.Split(c)`: one more part than there are separators.
fn split_by(text: &[u16], sep: u16) -> Vec<Vec<u16>> {
    if sep == b'\n' as u16 {
        return split_newlines(text);
    }
    text.split(|&u| u == sep).map(|p| p.to_vec()).collect()
}

/// `ChatManager.DrawColorCodedString(spriteBatch, font, string text, position, baseColor, rotation, origin, baseScale, maxWidth,
/// ignoreColors)`: the `sss` colour codes and the space-separated words, drawn word by word. Returns `result`.
#[allow(clippy::too_many_arguments)]
pub fn draw_colored_string(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, text: &[u16], position: [f32; 2], base_color: Rgba, rotation: f32, origin: [f32; 2], base_scale: [f32; 2], max_width: f32, ignore_colors: bool) -> Result<[f32; 2], UiError> {
    assert!(rotation == 0.0, "text rows with a rotation are not used by the UI (slow InternalDraw path not ported)");
    let font = fonts.font(id);
    let mut vector = position;
    let mut result = vector;
    let x = measure(fonts, id, &units(" "))[0];
    let mut color = base_color;
    let num = 1.0f32;
    let mut num2 = 0.0f32;
    let line_spacing = font.line_spacing as f32;
    let sss = units("sss");
    let sss1 = units("sss1");
    let sss2 = units("sss2");
    let sssr = units("sssr");
    for line in split_by(text, b'\n' as u16) {
        for part in split_by(&line, b':' as u16) {
            if part.starts_with(&sss) {
                if part.starts_with(&sss1) {
                    if !ignore_colors {
                        color = RED;
                    }
                } else if part.starts_with(&sss2) {
                    if !ignore_colors {
                        color = BLUE;
                    }
                } else if part.starts_with(&sssr) && !ignore_colors {
                    color = WHITE;
                }
                continue;
            }
            for (k, word) in split_by(&part, b' ' as u16).iter().enumerate() {
                if k != 0 {
                    vector[0] += x * base_scale[0] * num;
                }
                if max_width > 0.0 {
                    let num3 = measure(fonts, id, word)[0] * base_scale[0] * num;
                    if vector[0] - position[0] + num3 > max_width {
                        vector[0] = position[0];
                        vector[1] += line_spacing * num2 * base_scale[1];
                        result[1] = result[1].max(vector[1]);
                        num2 = 0.0;
                    }
                }
                if num2 < num {
                    num2 = num;
                }
                draw_string(batch, fonts, id, word, vector, color, origin, [base_scale[0] * num, base_scale[1] * num])?;
                vector[0] += measure(fonts, id, word)[0] * base_scale[0] * num;
                result[0] = result[0].max(vector[0]);
            }
        }
        vector[0] = position[0];
        vector[1] += line_spacing * num2 * base_scale[1];
        result[1] = result[1].max(vector[1]);
        num2 = 0.0;
    }
    Ok(result)
}

/// `ChatManager.DrawColorCodedStringShadow(spriteBatch, font, string text, position, baseColor, rotation, origin, baseScale,
/// maxWidth, spread)`: the four offsets of the `sss` string path, colours ignored.
#[allow(clippy::too_many_arguments)]
pub fn draw_colored_string_shadow(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, text: &[u16], position: [f32; 2], base_color: Rgba, rotation: f32, origin: [f32; 2], base_scale: [f32; 2], max_width: f32, spread: f32) -> Result<(), UiError> {
    for d in SHADOW_DIRECTIONS {
        draw_colored_string(batch, fonts, id, text, v2_add(position, v2_mul_s(d, spread)), base_color, rotation, origin, base_scale, max_width, true)?;
    }
    Ok(())
}

/// `ChatManager.DrawColorCodedStringWithShadow(spriteBatch, font, string text, position, baseColor, rotation, origin, scale,
/// maxWidth, spread)`: plain text (no width, no tag) is five `DrawString` rows; otherwise the text is parsed into snippets.
/// The inner `Err` is a blocked tag (item and achievement tags), as `parse_message` reports it; nothing is drawn then.
#[allow(clippy::too_many_arguments)]
pub fn draw_with_shadow(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, text: &[u16], position: [f32; 2], base_color: Rgba, rotation: f32, origin: [f32; 2], scale: [f32; 2], max_width: f32, spread: f32, input: &TextInput) -> Result<Result<(), chat::ChatError>, UiError> {
    assert!(rotation == 0.0, "text rows with a rotation are not used by the UI (slow InternalDraw path not ported)");
    let color = multiply_rgba(base_color, BLACK);
    if max_width < 0.0 && !may_need_parsing(text) {
        for d in SHADOW_DIRECTIONS {
            draw_string(batch, fonts, id, text, v2_add(position, v2_mul_s(d, spread)), color, origin, scale)?;
        }
        draw_string(batch, fonts, id, text, position, base_color, origin, scale)?;
        return Ok(Ok(()));
    }
    let mut snippets = match parse_message(text, base_color) {
        Ok(s) => s,
        Err(e) => return Ok(Err(e)),
    };
    chat::convert_normal_snippets(&mut snippets);
    let laid = layout(fonts, id, &snippets, scale, max_width);
    draw_snippets_shadow(batch, fonts, id, &laid, position, color, rotation, origin, scale, spread, input)?;
    draw_snippets(batch, fonts, id, &laid, position, rotation, origin, scale, None, input)?;
    Ok(Ok(()))
}

/// `Utils.DrawBorderString(sb, text, pos, color, scale, anchorx, anchory, maxCharactersDisplayed)` in `FontAssets.MouseText`:
/// `ChatManager.DrawColorCodedStringWithShadow` with spread 1.5 and the origin `anchor * MeasureString(text)` (zero without an
/// anchor). `max_chars` is `maxCharactersDisplayed` (-1 for none).
#[allow(clippy::too_many_arguments)]
pub fn draw_border_string(batch: &mut UiBatch, fonts: &TextFonts, text: &str, pos: [f32; 2], color: Rgba, scale: f32, anchor_x: f32, anchor_y: f32, max_chars: i32, input: &TextInput) -> Result<Result<(), chat::ChatError>, UiError> {
    let mut t = units(text);
    if max_chars != -1 {
        t = units(&crate::text::trim_user_string(text, max_chars as usize));
    }
    let id = FontId::MouseText;
    let origin = if anchor_x == 0.0 && anchor_y == 0.0 {
        [0.0, 0.0]
    } else {
        let m = measure(fonts, id, &t);
        [anchor_x * m[0], anchor_y * m[1]]
    };
    draw_with_shadow(batch, fonts, id, &t, pos, color, 0.0, origin, [scale, scale], -1.0, 1.5, input)
}

/// `Utils.DrawBorderStringMeasured`: the same draw, and the measure times the scale. The origin is always `anchor * measure`.
#[allow(clippy::too_many_arguments)]
pub fn draw_border_string_measured(batch: &mut UiBatch, fonts: &TextFonts, text: &str, pos: [f32; 2], color: Rgba, scale: f32, anchor_x: f32, anchor_y: f32, max_chars: i32, input: &TextInput) -> Result<(Result<(), chat::ChatError>, [f32; 2]), UiError> {
    let mut t = units(text);
    if max_chars != -1 {
        t = units(&crate::text::trim_user_string(text, max_chars as usize));
    }
    let id = FontId::MouseText;
    let m = measure(fonts, id, &t);
    let origin = [anchor_x * m[0], anchor_y * m[1]];
    let r = draw_with_shadow(batch, fonts, id, &t, pos, color, 0.0, origin, [scale, scale], -1.0, 1.5, input)?;
    Ok((r, [m[0] * scale, m[1] * scale]))
}

/// `Utils.DrawBorderStringBig` in `FontAssets.DeathText`: nine black offsets of one pixel (`i`, `j` from -1 to 1), then the
/// colour. The `maxCharactersDisplayed` trim is not applied (vanilla discards the `Substring`). Returns the measure times the
/// scale.
#[allow(clippy::too_many_arguments)]
pub fn draw_border_string_big(batch: &mut UiBatch, fonts: &TextFonts, text: &str, pos: [f32; 2], color: Rgba, scale: f32, anchor_x: f32, anchor_y: f32) -> Result<[f32; 2], UiError> {
    let id = FontId::DeathText;
    let t = units(text);
    let m = measure(fonts, id, &t);
    let origin = [anchor_x * m[0], anchor_y * m[1]];
    for i in -1..2 {
        for j in -1..2 {
            draw_string(batch, fonts, id, &t, v2_add(pos, [i as f32, j as f32]), BLACK, origin, [scale, scale])?;
        }
    }
    draw_string(batch, fonts, id, &t, pos, color, origin, [scale, scale])?;
    Ok([m[0] * scale, m[1] * scale])
}

/// `Utils.DrawBorderStringFourWay(sb, font, text, x, y, textColor, borderColor, origin, scale)`: four offsets of two pixels in
/// the border colour, then the text colour.
#[allow(clippy::too_many_arguments)]
pub fn draw_border_string_four_way(batch: &mut UiBatch, fonts: &TextFonts, id: FontId, text: &[u16], x: f32, y: f32, text_color: Rgba, border_color: Rgba, origin: [f32; 2], scale: f32) -> Result<(), UiError> {
    let mut color = border_color;
    for i in 0..5 {
        let pos = match i {
            0 => [x - 2.0, y],
            1 => [x + 2.0, y],
            2 => [x, y - 2.0],
            3 => [x, y + 2.0],
            _ => {
                color = text_color;
                [x, y]
            }
        };
        draw_string(batch, fonts, id, text, pos, color, origin, [scale, scale])?;
    }
    Ok(())
}
