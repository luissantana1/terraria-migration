//! The UI's drawing on the sprite layer (plan 70, 8b1): an ordered batch like vanilla's `SpriteBatch` in `Deferred` mode,
//! the state of its `Begin` (blend, sampler, transform matrix), a scissor stack, nine-slice panels and glyph runs.
//!
//! The batch does not draw. It turns vanilla-shaped calls into [`Sprite`]s in call order, and it keeps the call list in the
//! shape the UI recorder logs (`csharp/client/PortDiag/DrawRecorder.cs`: `texture`, the source rectangle, the destination
//! position or rectangle, colour, rotation, origin, scale, effects, depth, blend), so the next stops can compare call by call.
//! The sampler, the scissor and the matrix are not in the recorder's rows; they are in [`UiCall`] because the port needs
//! them, and the recorder gets them in 8b2.
//!
//! Drawing follows XNA's `SpriteBatch.Draw`: the destination position is where the origin lands; a destination rectangle
//! scales the source to its size (the origin is scaled with it, as XNA does); rotation is clockwise on screen about the
//! origin. A transform matrix is applied to the destination and turns the rotation; it has to be a rotation with a uniform
//! scale (what the UI uses), since a [`Sprite`] is an axis-aligned rectangle turned by one angle.

use crate::{Blend, Sprite, SpriteSampler, TextureId};

/// XNA's `SpriteEffects` bits.
pub const FLIP_HORIZONTALLY: u8 = 1;
pub const FLIP_VERTICALLY: u8 = 2;

/// A 2D affine map: `(x, y) -> (a·x + c·y + tx, b·x + d·y + ty)`, the matrix of vanilla's `Begin(transformMatrix)` for the
/// two-dimensional case.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine2 {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Affine2 {
    pub const IDENTITY: Affine2 = Affine2 { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

    /// A uniform scale about the origin.
    pub fn scale(s: f32) -> Self {
        Self { a: s, d: s, ..Self::IDENTITY }
    }

    pub fn apply(&self, p: [f32; 2]) -> [f32; 2] {
        [self.a * p[0] + self.c * p[1] + self.tx, self.b * p[0] + self.d * p[1] + self.ty]
    }

    /// `(scale, angle)` when the map is a rotation (clockwise on screen, as sprites turn) with a uniform scale: no skew and no
    /// reflection. `None` for any other matrix.
    pub fn similarity(&self) -> Option<(f32, f32)> {
        let eps = 1e-5 * (1.0 + self.a.abs() + self.b.abs());
        if (self.a - self.d).abs() > eps || (self.b + self.c).abs() > eps {
            return None;
        }
        let s = (self.a * self.a + self.b * self.b).sqrt();
        Some((s, if s == 0.0 { 0.0 } else { self.b.atan2(self.a) }))
    }
}

/// Vanilla's `DrawSplicedPanel` margins (`leftEnd`, `rightEnd`, `topEnd`, `bottomEnd`), in source pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Margins {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

/// One glyph of a run: the glyph's page, its rectangle in that page, and the top-left of its drawn rectangle relative to the
/// text origin, unscaled (`trs_assets::Font::layout`'s `Placed`, which already includes the glyph's padding).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub page: u32,
    pub src: [i32; 4],
    pub x: f32,
    pub y: f32,
}

/// One glyph's `SpriteBatch.Draw` of a text row: the page texture and its size, the glyph's rectangle in it, the drawn position
/// (rotation 0, origin 0, the row's scale), and whether it draws anything (a rectangle with no area does not).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphDraw {
    pub texture: TextureId,
    pub tex_size: [u32; 2],
    pub src: [i32; 4],
    pub pos: [f32; 2],
    pub drawn: bool,
}

/// The destination of a texture draw: a position (the origin lands there) or a rectangle (the source is stretched to it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dst {
    Pos([f32; 2]),
    Rect([i32; 4]),
}

/// One call of the batch, in the recorder's shape plus the port's sampler and clip. `drawn` is false for a call whose source
/// rectangle has no area: vanilla's draw of it shows nothing (`VALIDATION_RULES.md`, the user's decision of 2026-12-08), so no
/// sprite is made for it, but the call is still listed.
#[derive(Clone, Debug, PartialEq)]
pub enum UiCall {
    Texture {
        texture: TextureId,
        tex_size: [u32; 2],
        src: Option<[i32; 4]>,
        dst: Dst,
        color: [u8; 4],
        rot: f32,
        origin: [f32; 2],
        scale: [f32; 2],
        fx: u8,
        depth: f32,
        blend: Blend,
        sampler: SpriteSampler,
        clip: Option<[i32; 4]>,
        drawn: bool,
    },
    Text {
        font: String,
        text: String,
        pos: [f32; 2],
        color: [u8; 4],
        rot: f32,
        origin: [f32; 2],
        scale: [f32; 2],
        fx: u8,
        depth: f32,
        blend: Blend,
        sampler: SpriteSampler,
        clip: Option<[i32; 4]>,
        /// The glyph draws of the row, in vanilla's order (`text_run`; empty for `text`): the `SpriteBatch.Draw` calls that
        /// `DynamicSpriteFont.InternalDrawFast` makes, each with the row's colour, scale, effects and depth (plan 70, 8b4 slice 4).
        glyphs: Vec<GlyphDraw>,
    },
}

/// Misuse of the batch: vanilla throws in these cases too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiError {
    /// A draw, a clip or an `end` with no `begin` open.
    NoBatch,
    /// A `begin` while one is open.
    AlreadyOpen,
    /// A `pop_clip` with an empty stack.
    NoClip,
    /// A transform matrix that is not a uniform scale with a rotation (skew or reflection).
    UnsupportedMatrix,
}

impl std::fmt::Display for UiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            UiError::NoBatch => "no sprite batch is open",
            UiError::AlreadyOpen => "a sprite batch is already open",
            UiError::NoClip => "no clip rectangle to pop",
            UiError::UnsupportedMatrix => "the transform matrix is not a rotation with a uniform scale",
        })
    }
}

impl std::error::Error for UiError {}

/// One `Begin` of the batch: the state it opened with (`scissor` is the device scissor when the test is on, `None` when off).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BatchBegin {
    pub call_index: usize,
    pub blend: Blend,
    pub sampler: SpriteSampler,
    pub matrix: Option<Affine2>,
    pub scissor: Option<[i32; 4]>,
}

#[derive(Clone, Copy, Debug)]
struct BatchState {
    blend: Blend,
    sampler: SpriteSampler,
    matrix: Option<Affine2>,
}

/// One UI frame's sprites, in call order (`SpriteSortMode.Deferred`). `begin` opens a batch with its state; the draws append
/// sprites and calls; `end` closes it. The clip stack lives in the batch and is empty at each `begin`.
#[derive(Clone, Debug, Default)]
pub struct UiBatch {
    begins: Vec<BatchBegin>,
    sprites: Vec<Sprite>,
    calls: Vec<UiCall>,
    open: Option<BatchState>,
    /// The scissor stack in device pixels (x0, y0, x1, y1): each entry is the intersection with the one below it.
    clips: Vec<[i32; 4]>,
}

impl UiBatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens a batch (vanilla's `SpriteBatch.Begin` with `SpriteSortMode.Deferred`), with the scissor test off.
    pub fn begin(&mut self, blend: Blend, sampler: SpriteSampler, matrix: Option<Affine2>) -> Result<(), UiError> {
        self.begin_scissored(blend, sampler, matrix, None)
    }

    /// Opens a batch with the device scissor set (plan 70, 8b3a): `Some((x, y, w, h))` is a scissor test on that rectangle,
    /// which REPLACES the scissor (vanilla's `GraphicsDevice.ScissorRectangle = ...` before `Begin`, not an intersection);
    /// `None` is the scissor test off. The begin is logged (`begins`) with the call count, for the batch rows of the check.
    pub fn begin_scissored(&mut self, blend: Blend, sampler: SpriteSampler, matrix: Option<Affine2>, scissor: Option<[i32; 4]>) -> Result<(), UiError> {
        if self.open.is_some() {
            return Err(UiError::AlreadyOpen);
        }
        if let Some(m) = matrix {
            if m.similarity().is_none() {
                return Err(UiError::UnsupportedMatrix);
            }
        }
        self.open = Some(BatchState { blend, sampler, matrix });
        self.clips.clear();
        if let Some([x, y, w, h]) = scissor {
            self.clips.push([x, y, x.saturating_add(w.max(0)), y.saturating_add(h.max(0))]);
        }
        self.begins.push(BatchBegin { call_index: self.calls.len(), blend, sampler, matrix, scissor });
        Ok(())
    }

    /// The batch begins so far, in order (`call_index` is the number of calls listed before the begin).
    pub fn begins(&self) -> &[BatchBegin] {
        &self.begins
    }

    /// Drops an open batch and its clip stack, as if its `end` had run; true when one was open. A layer that returns an error between
    /// its `begin` and `end` leaves the batch open, and the client calls this before the next layer so one failure does not take the
    /// rest of the frame down with `AlreadyOpen`.
    pub fn abandon_open(&mut self) -> bool {
        self.clips.clear();
        self.open.take().is_some()
    }

    /// The open batch's sampler.
    pub fn sampler(&self) -> Result<SpriteSampler, UiError> {
        Ok(self.open.as_ref().ok_or(UiError::NoBatch)?.sampler)
    }

    /// Changes the open batch's sampler (vanilla's `End` and `Begin` with the same matrix and another `SamplerState`).
    pub fn set_sampler(&mut self, sampler: SpriteSampler) -> Result<(), UiError> {
        self.open.as_mut().ok_or(UiError::NoBatch)?.sampler = sampler;
        Ok(())
    }

    /// Closes the batch (`SpriteBatch.End`).
    pub fn end(&mut self) -> Result<(), UiError> {
        self.open.take().ok_or(UiError::NoBatch)?;
        self.clips.clear();
        Ok(())
    }

    /// Intersects the scissor with a device-pixel rectangle (x, y, w, h), as vanilla's `ScissorRectangle` does.
    /// The matrix does not turn it. A rectangle with no area clips everything after it.
    pub fn push_clip(&mut self, x: i32, y: i32, w: i32, h: i32) -> Result<(), UiError> {
        self.open.ok_or(UiError::NoBatch)?;
        let r = [x, y, x.saturating_add(w.max(0)), y.saturating_add(h.max(0))];
        let next = match self.clips.last() {
            Some(t) => {
                let x0 = r[0].max(t[0]);
                let y0 = r[1].max(t[1]);
                [x0, y0, r[2].min(t[2]).max(x0), r[3].min(t[3]).max(y0)]
            }
            None => r,
        };
        self.clips.push(next);
        Ok(())
    }

    /// The device scissor now, as (x, y, w, h): the top of the clip stack; `None` is the whole target (plan 70, 8b3a: the
    /// overflow walk reads it before it ends the batch, as vanilla's `GraphicsDevice.ScissorRectangle`).
    pub fn device_scissor(&self) -> Option<[i32; 4]> {
        self.clips.last().map(|r| [r[0], r[1], r[2] - r[0], r[3] - r[1]])
    }

    /// Restores the scissor to what it was before the matching `push_clip`.
    pub fn pop_clip(&mut self) -> Result<(), UiError> {
        self.open.ok_or(UiError::NoBatch)?;
        self.clips.pop().map(|_| ()).ok_or(UiError::NoClip)
    }

    /// The scissor now in force as a [`Sprite::clip`] rectangle (x, y, w, h), `None` for the whole target.
    fn clip_now(&self) -> Option<[i32; 4]> {
        self.clips.last().map(|c| [c[0], c[1], c[2] - c[0], c[3] - c[1]])
    }

    /// One texture draw (`SpriteBatch.Draw` with a texture, a source rectangle or the whole texture, and a destination). The
    /// source is `src` or the whole texture; a source with no area draws nothing (the call is listed with `drawn` false).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        texture: TextureId,
        tex_size: [u32; 2],
        src: Option<[i32; 4]>,
        dst: Dst,
        color: [u8; 4],
        rot: f32,
        origin: [f32; 2],
        scale: [f32; 2],
        fx: u8,
        depth: f32,
    ) -> Result<(), UiError> {
        let st = self.open.ok_or(UiError::NoBatch)?;
        let s = src.unwrap_or([0, 0, tex_size[0] as i32, tex_size[1] as i32]);
        let drawn = s[2] > 0 && s[3] > 0;
        let clip = self.clip_now();
        self.calls.push(UiCall::Texture {
            texture,
            tex_size,
            src,
            dst,
            color,
            rot,
            origin,
            scale,
            fx,
            depth,
            blend: st.blend,
            sampler: st.sampler,
            clip,
            drawn,
        });
        if !drawn {
            return Ok(());
        }
        let (x, y, w, h) = match dst {
            Dst::Pos(p) => (p[0], p[1], s[2] as f32 * scale[0], s[3] as f32 * scale[1]),
            Dst::Rect(r) => (r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32),
        };
        let sprite = Sprite {
            texture,
            src: [s[0] as f32, s[1] as f32, s[2] as f32, s[3] as f32],
            dst: [x, y, w, h],
            color: rgba(color),
            corners: None,
            rot,
            origin,
            flip_x: fx & FLIP_HORIZONTALLY != 0,
            flip_y: fx & FLIP_VERTICALLY != 0,
            blend: st.blend,
            shader: crate::ShaderId::NONE,
            params: [0.0; 8],
            dye: None,
            dye_image: None,
            clip: clip.map(|c| c.map(|v| v as f32)),
            sampler: st.sampler,
        };
        self.emit(sprite, st);
        Ok(())
    }

    /// A quad made elsewhere (a player's body, with its dyes): through the batch's matrix, blend and clip, with its own sampler.
    pub fn push(&mut self, sprite: Sprite) -> Result<(), UiError> {
        let st = self.open.ok_or(UiError::NoBatch)?;
        let clip = self.clip_now().map(|c| c.map(|v| v as f32));
        self.emit(Sprite { blend: st.blend, clip, ..sprite }, st);
        Ok(())
    }

    /// A stretched or positioned draw with the rotation, origin and scale vanilla's overload takes; the common case.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_at(&mut self, texture: TextureId, tex_size: [u32; 2], src: Option<[i32; 4]>, pos: [f32; 2], color: [u8; 4], rot: f32, origin: [f32; 2], scale: [f32; 2], fx: u8, depth: f32) -> Result<(), UiError> {
        self.draw(texture, tex_size, src, Dst::Pos(pos), color, rot, origin, scale, fx, depth)
    }

    /// `SpriteBatch.Draw(texture, destinationRectangle, sourceRectangle, color)`: the source stretched to the rectangle.
    pub fn draw_rect(&mut self, texture: TextureId, tex_size: [u32; 2], src: Option<[i32; 4]>, dst: [i32; 4], color: [u8; 4]) -> Result<(), UiError> {
        self.draw(texture, tex_size, src, Dst::Rect(dst), color, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)
    }

    /// Vanilla's `Utils.DrawSplicedPanel`, ported line by line: nine rectangle draws (in vanilla's order) of a texture of
    /// `tex_size` into the panel `(x, y, w, h)`, with the panel clamped up to the margins. Its quirk is kept: the top right
    /// piece takes its width from `top` and its height from `right`, as the vanilla call does.
    pub fn nine_slice(&mut self, texture: TextureId, tex_size: [u32; 2], panel: [i32; 4], margins: Margins, color: [u8; 4]) -> Result<(), UiError> {
        for (dst, src) in nine_slice_pieces(tex_size[0] as i32, tex_size[1] as i32, panel, margins) {
            self.draw_rect(texture, tex_size, Some(src), dst, color)?;
        }
        Ok(())
    }

    /// A glyph run: `text` as the font's layout placed it (`glyphs`), drawn with `SpriteFont.DrawString`'s transform: each
    /// glyph sits at `pos + R(rot)·(scale ⊙ (glyph − origin))` and is turned about its own top left. `pages` holds the
    /// renderer's texture of each font page. One call is listed, as the recorder lists one text line.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, font: &str, text: &str, glyphs: &[Glyph], pages: &[TextureId], pos: [f32; 2], color: [u8; 4], rot: f32, origin: [f32; 2], scale: [f32; 2], fx: u8, depth: f32) -> Result<(), UiError> {
        let st = self.open.ok_or(UiError::NoBatch)?;
        let clip = self.clip_now();
        self.calls.push(UiCall::Text {
            font: font.to_string(),
            text: text.to_string(),
            pos,
            color,
            rot,
            origin,
            scale,
            fx,
            depth,
            blend: st.blend,
            sampler: st.sampler,
            clip,
            glyphs: Vec::new(),
        });
        let (sin, cos) = if rot == 0.0 { (0.0, 1.0) } else { rot.sin_cos() };
        for g in glyphs {
            let [sx, sy, sw, sh] = g.src;
            if sw <= 0 || sh <= 0 {
                continue;
            }
            let (ox, oy) = ((g.x - origin[0]) * scale[0], (g.y - origin[1]) * scale[1]);
            let landing = [pos[0] + cos * ox - sin * oy, pos[1] + sin * ox + cos * oy];
            let Some(&tex) = pages.get(g.page as usize) else { continue };
            let sprite = Sprite {
                texture: tex,
                src: [sx as f32, sy as f32, sw as f32, sh as f32],
                dst: [landing[0], landing[1], sw as f32 * scale[0], sh as f32 * scale[1]],
                color: rgba(color),
                corners: None,
                rot,
                origin: [0.0; 2],
                flip_x: fx & FLIP_HORIZONTALLY != 0,
                flip_y: fx & FLIP_VERTICALLY != 0,
                blend: st.blend,
                shader: crate::ShaderId::NONE,
                params: [0.0; 8],
                dye: None,
                dye_image: None,
                clip: clip.map(|c| c.map(|v| v as f32)),
                sampler: st.sampler,
            };
            self.emit(sprite, st);
        }
        Ok(())
    }

    /// A glyph run of the rotation-0 `DrawString` path (`InternalDrawFast`): the glyphs are already placed in absolute
    /// drawn positions (`trs_assets::Font::draw_positions`, with the origin and the scale applied there), so each sprite sits
    /// at its glyph's `x, y` with the size `src * scale` and no further transform. The call is listed as one text line
    /// (`pos`, `origin` and `scale` are the `DrawString` arguments, for the recorder's shape).
    #[allow(clippy::too_many_arguments)]
    pub fn text_run(&mut self, font: &str, text: &str, glyphs: &[Glyph], pages: &[(TextureId, [u32; 2])], pos: [f32; 2], color: [u8; 4], origin: [f32; 2], scale: [f32; 2], fx: u8, depth: f32) -> Result<(), UiError> {
        let st = self.open.ok_or(UiError::NoBatch)?;
        let clip = self.clip_now();
        let mut draws = Vec::with_capacity(glyphs.len());
        for g in glyphs {
            if let Some(&(tex, size)) = pages.get(g.page as usize) {
                draws.push(GlyphDraw { texture: tex, tex_size: size, src: g.src, pos: [g.x, g.y], drawn: g.src[2] > 0 && g.src[3] > 0 });
            }
        }
        self.calls.push(UiCall::Text {
            font: font.to_string(),
            text: text.to_string(),
            pos,
            color,
            rot: 0.0,
            origin,
            scale,
            fx,
            depth,
            blend: st.blend,
            sampler: st.sampler,
            clip,
            glyphs: draws,
        });
        for g in glyphs {
            let [sx, sy, sw, sh] = g.src;
            if sw <= 0 || sh <= 0 {
                continue;
            }
            let Some(&(tex, _)) = pages.get(g.page as usize) else { continue };
            let sprite = Sprite {
                texture: tex,
                src: [sx as f32, sy as f32, sw as f32, sh as f32],
                dst: [g.x, g.y, sw as f32 * scale[0], sh as f32 * scale[1]],
                color: rgba(color),
                corners: None,
                rot: 0.0,
                origin: [0.0; 2],
                flip_x: fx & FLIP_HORIZONTALLY != 0,
                flip_y: fx & FLIP_VERTICALLY != 0,
                blend: st.blend,
                shader: crate::ShaderId::NONE,
                params: [0.0; 8],
                dye: None,
                dye_image: None,
                clip: clip.map(|c| c.map(|v| v as f32)),
                sampler: st.sampler,
            };
            self.emit(sprite, st);
        }
        Ok(())
    }

    /// Applies the batch's matrix to a sprite given in the UI's own coordinates and appends it. The matrix maps the destination
    /// point and scales the size; the rotation adds the matrix's angle. The source and the origin (source pixels) are unchanged.
    fn emit(&mut self, mut s: Sprite, st: BatchState) {
        if let Some(m) = st.matrix {
            if let Some((k, angle)) = m.similarity() {
                let p = m.apply([s.dst[0], s.dst[1]]);
                s.dst = [p[0], p[1], s.dst[2] * k, s.dst[3] * k];
                s.rot += angle;
            }
        }
        self.sprites.push(s);
    }

    /// Draws the sprites from the `from`-th on with a pass (an effect applied between two draws of an immediate batch).
    pub fn shade_from(&mut self, from: usize, shader: crate::ShaderId, params: [f32; 8]) {
        for s in &mut self.sprites[from..] {
            (s.shader, s.params) = (shader, params);
        }
    }

    /// The sprites so far, in call order.
    pub fn sprites(&self) -> &[Sprite] {
        &self.sprites
    }

    /// The calls so far, in call order (all of them, the ones with no area included).
    pub fn calls(&self) -> &[UiCall] {
        &self.calls
    }

    /// Takes the sprites and the calls, leaving the batch empty and closed.
    pub fn take(&mut self) -> (Vec<Sprite>, Vec<UiCall>) {
        self.open = None;
        self.clips.clear();
        self.begins.clear();
        (std::mem::take(&mut self.sprites), std::mem::take(&mut self.calls))
    }
}

/// A colour as vanilla's `Color` bytes, straight (not premultiplied), as a float RGBA in 0..1.
fn rgba(c: [u8; 4]) -> [f32; 4] {
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, c[3] as f32 / 255.0]
}

/// The nine `(destination, source)` rectangles of `Utils.DrawSplicedPanel`, in vanilla's call order, for a texture of
/// `tex_w` × `tex_h` and a panel `(x, y, w, h)`. The panel is first clamped up to the margins, as vanilla does.
pub fn nine_slice_pieces(tex_w: i32, tex_h: i32, panel: [i32; 4], m: Margins) -> [([i32; 4], [i32; 4]); 9] {
    let [x, y, mut w, mut h] = panel;
    let (l, r, t, b) = (m.left, m.right, m.top, m.bottom);
    if w < l + r {
        w = l + r;
    }
    if h < t + b {
        h = t + b;
    }
    [
        ([x, y, l, t], [0, 0, l, t]),
        ([x + l, y, w - l - r, t], [l, 0, tex_w - l - r, t]),
        // Vanilla's call: the width is `topEnd` and the height `rightEnd` (kept as written).
        ([x + w - r, y, t, r], [tex_w - r, 0, r, t]),
        ([x, y + t, l, h - t - b], [0, t, l, tex_h - t - b]),
        ([x + l, y + t, w - l - r, h - t - b], [l, t, tex_w - l - r, tex_h - t - b]),
        ([x + w - r, y + t, r, h - t - b], [tex_w - r, t, r, tex_h - t - b]),
        ([x, y + h - b, l, b], [0, tex_h - b, l, b]),
        ([x + l, y + h - b, w - l - r, b], [l, tex_h - b, tex_w - l - r, b]),
        ([x + w - r, y + h - b, r, b], [tex_w - r, tex_h - b, r, b]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn similarity_accepts_rotation_and_uniform_scale_only() {
        assert_eq!(Affine2::IDENTITY.similarity(), Some((1.0, 0.0)));
        assert_eq!(Affine2::scale(2.0).similarity(), Some((2.0, 0.0)));
        let quarter = Affine2 { a: 0.0, b: 2.0, c: -2.0, d: 0.0, tx: 0.0, ty: 0.0 };
        let (k, angle) = quarter.similarity().unwrap();
        assert!((k - 2.0).abs() < 1e-6 && (angle - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        // Skew and reflection are not similarities.
        assert_eq!(Affine2 { c: 0.5, ..Affine2::IDENTITY }.similarity(), None);
        assert_eq!(Affine2 { d: -1.0, ..Affine2::IDENTITY }.similarity(), None);
    }

    /// The nine pieces of a 16 × 16 texture with margins 4 and a 40 × 30 panel at (10, 20), by hand.
    #[test]
    fn nine_slice_pieces_match_the_hand_computed_rectangles() {
        let p = nine_slice_pieces(16, 16, [10, 20, 40, 30], Margins { left: 4, right: 4, top: 4, bottom: 4 });
        assert_eq!(p[0], ([10, 20, 4, 4], [0, 0, 4, 4]));
        assert_eq!(p[1], ([14, 20, 32, 4], [4, 0, 8, 4]));
        assert_eq!(p[2], ([46, 20, 4, 4], [12, 0, 4, 4]));
        assert_eq!(p[4], ([14, 24, 32, 22], [4, 4, 8, 8]));
        assert_eq!(p[8], ([46, 46, 4, 4], [12, 12, 4, 4]));
    }

    /// The nine cases of the CPU check: the panel clamp, the 1 px panels, unequal margins, a texture with no middle (a
    /// zero-area source), zero margins and the vanilla top-right quirk.
    #[test]
    fn nine_slice_cases() {
        let eq = Margins { left: 4, right: 4, top: 4, bottom: 4 };
        // 1. Panel exactly the margins' size: the middle has no area.
        let p = nine_slice_pieces(16, 16, [0, 0, 8, 8], eq);
        assert_eq!((p[4].0[2], p[4].0[3]), (0, 0));
        // 2. A panel smaller than the margins is clamped up to them.
        assert_eq!(nine_slice_pieces(16, 16, [0, 0, 5, 5], eq), nine_slice_pieces(16, 16, [0, 0, 8, 8], eq));
        // 3. A 1 px panel, in both directions.
        assert_eq!(nine_slice_pieces(16, 16, [0, 0, 1, 1], eq), nine_slice_pieces(16, 16, [0, 0, 8, 8], eq));
        // 4. A 1 px margin on a 1 px panel is a 1 px square, with the middle of 0 px.
        let one = Margins { left: 1, right: 1, top: 1, bottom: 1 };
        let p = nine_slice_pieces(3, 3, [5, 5, 1, 1], one);
        assert_eq!(p[4], ([6, 6, 0, 0], [1, 1, 1, 1]));
        // 5. Unequal margins: left 3, right 5, top 2, bottom 6 on a 20 × 18 texture, a 33 × 27 panel.
        let u = Margins { left: 3, right: 5, top: 2, bottom: 6 };
        let p = nine_slice_pieces(20, 18, [0, 0, 33, 27], u);
        assert_eq!(p[4], ([3, 2, 25, 19], [3, 2, 12, 10]));
        assert_eq!(p[8], ([28, 21, 5, 6], [15, 12, 5, 6]));
        // 6. A texture exactly as wide as the two side margins: the middle source has no area (drawn as nothing).
        let p = nine_slice_pieces(8, 8, [0, 0, 20, 20], eq);
        assert_eq!(p[1].1[2], 0);
        // 7. Zero margins: the centre is the whole panel and the source the whole texture.
        let z = Margins { left: 0, right: 0, top: 0, bottom: 0 };
        assert_eq!(nine_slice_pieces(16, 12, [3, 4, 30, 20], z)[4], ([3, 4, 30, 20], [0, 0, 16, 12]));
        // 8. A large panel: the middle stretches, the corners keep their size.
        let p = nine_slice_pieces(16, 16, [0, 0, 1000, 500], eq);
        assert_eq!(p[4].0, [4, 4, 992, 492]);
        assert_eq!(p[8].0, [996, 496, 4, 4]);
        // 9. The vanilla quirk: unequal top and right margins give the top right piece a swapped size.
        let q = Margins { left: 2, right: 3, top: 5, bottom: 2 };
        let p = nine_slice_pieces(10, 10, [0, 0, 20, 20], q);
        assert_eq!(p[2], ([17, 0, 5, 3], [7, 0, 3, 5]));
    }

    #[test]
    fn pieces_tile_the_panel_when_top_equals_right() {
        // The top and right margins are equal, so the vanilla quirk does not break the tiling.
        let m = Margins { left: 3, right: 2, top: 2, bottom: 2 };
        let panel = [7, 9, 31, 23];
        let p = nine_slice_pieces(12, 9, panel, m);
        let mut covered = vec![0u8; 31 * 23];
        for (dst, _) in p {
            for y in dst[1]..dst[1] + dst[3] {
                for x in dst[0]..dst[0] + dst[2] {
                    covered[((y - panel[1]) * 31 + (x - panel[0])) as usize] += 1;
                }
            }
        }
        assert!(covered.iter().all(|&n| n == 1), "every pixel of the panel is in exactly one piece");
    }

    #[test]
    fn a_source_with_no_area_draws_nothing_but_is_listed() {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        b.nine_slice(TextureId(3), [8, 8], [0, 0, 20, 20], Margins { left: 4, right: 4, top: 4, bottom: 4 }, [255; 4]).unwrap();
        b.end().unwrap();
        assert_eq!(b.calls().len(), 9);
        // Only the four corners have a source with area: the middle pieces of an 8 × 8 texture with margins 4 are empty.
        assert_eq!(b.sprites().len(), 4);
        assert!(matches!(&b.calls()[1], UiCall::Texture { drawn: false, .. }));
    }

    #[test]
    fn scissor_stack_intersects_and_pops() {
        let mut b = UiBatch::new();
        assert_eq!(b.push_clip(0, 0, 10, 10), Err(UiError::NoBatch));
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        b.push_clip(0, 0, 10, 10).unwrap();
        b.push_clip(5, 5, 10, 10).unwrap();
        assert_eq!(b.clip_now(), Some([5, 5, 5, 5]), "intersection of the two");
        b.push_clip(20, 20, 5, 5).unwrap();
        assert_eq!(b.clip_now(), Some([20, 20, 0, 0]), "disjoint: no area");
        b.pop_clip().unwrap();
        assert_eq!(b.clip_now(), Some([5, 5, 5, 5]));
        b.pop_clip().unwrap();
        b.pop_clip().unwrap();
        assert_eq!(b.pop_clip(), Err(UiError::NoClip));
        assert_eq!(b.clip_now(), None);
        b.end().unwrap();
        assert_eq!(b.end(), Err(UiError::NoBatch));
    }

    #[test]
    fn a_batch_is_deferred_and_keeps_its_state_per_draw() {
        let mut b = UiBatch::new();
        b.begin(Blend::Additive, SpriteSampler::Linear, Some(Affine2::scale(2.0))).unwrap();
        assert_eq!(b.begin(Blend::Alpha, SpriteSampler::Point, None), Err(UiError::AlreadyOpen));
        b.push_clip(0, 0, 4, 4).unwrap();
        b.draw_at(TextureId(1), [8, 8], None, [10.0, 10.0], [255; 4], 0.0, [0.0; 2], [1.0; 2], 0, 0.0).unwrap();
        b.pop_clip().unwrap();
        b.draw_at(TextureId(1), [8, 8], None, [0.0, 0.0], [255; 4], 0.0, [0.0; 2], [1.0; 2], 0, 0.0).unwrap();
        b.end().unwrap();
        let s = b.sprites();
        assert_eq!(s.len(), 2);
        // The matrix scales the destination point and the size; the first draw is clipped, the second is not.
        assert_eq!(s[0].dst, [20.0, 20.0, 16.0, 16.0]);
        assert_eq!(s[0].clip, Some([0.0, 0.0, 4.0, 4.0]));
        assert_eq!(s[1].clip, None);
        assert!(s.iter().all(|x| x.blend == Blend::Additive && x.sampler == SpriteSampler::Linear));
        // Calls keep their order and the recorder's fields.
        assert!(matches!(&b.calls()[0], UiCall::Texture { dst: Dst::Pos(p), .. } if *p == [10.0, 10.0]));
    }

    #[test]
    fn a_text_run_places_each_glyph_at_its_absolute_position() {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let glyphs = [
            Glyph { page: 0, src: [0, 0, 4, 8], x: 11.5, y: 7.0 },
            Glyph { page: 0, src: [4, 0, 0, 8], x: 20.0, y: 7.0 },
            Glyph { page: 1, src: [0, 0, 3, 12], x: 25.25, y: 9.5 },
        ];
        b.text_run("F", "AB ", &glyphs, &[(TextureId(9), [64, 64]), (TextureId(10), [32, 32])], [16.0, 32.0], [255; 4], [0.0; 2], [0.5, 2.0], 0, 0.0).unwrap();
        b.end().unwrap();
        let s = b.sprites();
        // The empty source (width 0) draws nothing; the others sit at their own x, y and are sized by the scale.
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].dst, [11.5, 7.0, 2.0, 16.0]);
        assert_eq!(s[0].texture, TextureId(9));
        assert_eq!(s[1].dst, [25.25, 9.5, 1.5, 24.0]);
        assert_eq!(s[1].texture, TextureId(10));
        assert_eq!(s[1].rot, 0.0);
        // One text line, with the DrawString arguments.
        assert!(matches!(&b.calls()[0], UiCall::Text { text, pos, origin, scale, .. } if text == "AB " && *pos == [16.0, 32.0] && *origin == [0.0; 2] && *scale == [0.5, 2.0]));
    }

    #[test]
    fn a_rotated_matrix_turns_the_sprite_and_its_position() {
        let mut b = UiBatch::new();
        // Quarter turn (clockwise on screen: x axis to y axis) and a scale of 2.
        let m = Affine2 { a: 0.0, b: 2.0, c: -2.0, d: 0.0, tx: 100.0, ty: 0.0 };
        b.begin(Blend::Alpha, SpriteSampler::Point, Some(m)).unwrap();
        b.draw_at(TextureId(1), [4, 4], None, [1.0, 2.0], [255; 4], 0.25, [0.0; 2], [1.0; 2], 0, 0.0).unwrap();
        b.end().unwrap();
        let s = b.sprites()[0];
        // (1, 2) -> (2·0 + (-2)·2 + 100, 2·1 + 0) = (96, 2).
        assert!((s.dst[0] - 96.0).abs() < 1e-4 && (s.dst[1] - 2.0).abs() < 1e-4);
        assert!((s.dst[2] - 8.0).abs() < 1e-4 && (s.dst[3] - 8.0).abs() < 1e-4);
        assert!((s.rot - (0.25 + std::f32::consts::FRAC_PI_2)).abs() < 1e-5);
        let bad = Affine2 { c: 0.5, ..Affine2::IDENTITY };
        assert_eq!(b.begin(Blend::Alpha, SpriteSampler::Point, Some(bad)), Err(UiError::UnsupportedMatrix));
    }

    #[test]
    fn glyph_run_places_each_glyph_at_the_layout_position() {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Point, None).unwrap();
        let glyphs = [
            Glyph { page: 0, src: [0, 0, 4, 8], x: 1.0, y: 1.0 },
            Glyph { page: 0, src: [4, 0, 3, 8], x: 7.0, y: 2.0 },
            Glyph { page: 0, src: [0, 0, 0, 0], x: 9.0, y: 2.0 },
        ];
        b.text("F", "AB ", &glyphs, &[TextureId(9)], [16.0, 32.0], [255; 4], 0.0, [0.0; 2], [1.0; 2], 0, 0.0).unwrap();
        b.end().unwrap();
        let s = b.sprites();
        assert_eq!(s.len(), 2, "the glyph with no area is not drawn");
        assert_eq!(s[0].dst, [17.0, 33.0, 4.0, 8.0]);
        assert_eq!(s[1].dst, [23.0, 34.0, 3.0, 8.0]);
        assert_eq!(b.calls().len(), 1, "one text call, as the recorder lists one text line");
    }
}
