//! The map overlay draw context (plan 70, 8f1a): `Terraria.Map.MapOverlayDrawContext` (pristine `Map/MapOverlayDrawContext.cs`
//! 1-238) and the `SpriteFrame` it takes (pristine `DataStructures/SpriteFrame.cs`, `GetSourceRectangle` and padding 2).
//!
//! The context maps a world position to the map's screen position (`(p - mapPosition) * mapScale + mapOffset`), optionally
//! culls it against a clipping rectangle, and draws a sprite there. `Draw` returns whether the mouse is over the sprite;
//! `DrawClamped` pins an off-screen sprite to the screen border and draws the off-screen arrow (the offscreen texture's frame
//! (2, 1) of a 3 by 3 sheet) when the sprite is off screen and not hovered.
//!
//! Client-kept view values (the `MapViewState` of the scope, realised as these six fields, not a new struct): the map position,
//! the offset, the clipping rectangle, `mapScale`, the draw scale (`Main.mapFullscreenScale` or the minimap's), and the opacity
//! (`alpha / 255`, from `MapIconOverlay`). Per-frame caller inputs: `mouse_screen` (`Main.MouseScreen`) and `screen`
//! (`Main.screenWidth`, `Main.screenHeight`). The textures are caller inputs (`Tex`, by asset name through `Assets`).
//!
//! Float to int: every C# `(int)` of a float goes through `cs_int`, which gives `i32::MIN` for NaN and out-of-range values (the
//! x86 conversion that vanilla runs), so a degenerate clamp (a zero denominator) matches vanilla's integers, not Rust's saturation.
//!
//! Colours: `Color.White * opacity` and `color * opacity` use `color_mul` (the FNA truncation of decision 98).
//! No writes and no out events: the context only draws and returns values. Gaps are in the status section (plan 70, "8f1a-c status").

use trs_render::ui::{UiBatch, UiError};

use crate::draw::{color_mul, Tex};
use crate::style::Alignment;

/// `Color.White`.
pub const WHITE: [u8; 4] = [255, 255, 255, 255];

/// C# `(int)` of a float: truncation toward zero; NaN and values outside the `int` range give `i32::MIN` (x86 `cvttss2si`).
pub fn cs_int(v: f32) -> i32 {
    if v.is_nan() || v >= 2147483648.0 || v < -2147483648.0 {
        i32::MIN
    } else {
        v as i32
    }
}

/// `Vector2.ToPoint()` (Utils.cs 1911): `(int)X`, `(int)Y`.
pub fn to_point(v: [f32; 2]) -> [i32; 2] {
    [cs_int(v[0]), cs_int(v[1])]
}

/// `Rectangle.Contains(Point)`: `X <= x < X + Width` and `Y <= y < Y + Height`.
pub fn rect_contains(r: [i32; 4], p: [i32; 2]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}

/// `Utils.Frame(tex, horizontalFrames, verticalFrames, frameX, frameY)` (Utils.cs 1389): the cell of a sheet, no padding.
pub fn frame_rect(tex: [u32; 2], columns: i32, rows: i32, column: i32, row: i32) -> [i32; 4] {
    let w = tex[0] as i32 / columns;
    let h = tex[1] as i32 / rows;
    [w * column, h * row, w, h]
}

/// `Terraria.DataStructures.SpriteFrame`: the sheet's columns and rows, the current cell, and the padding (2 and 2 by default).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteFrame {
    pub columns: i32,
    pub rows: i32,
    pub column: i32,
    pub row: i32,
    pub padding: [i32; 2],
}

impl SpriteFrame {
    /// `new SpriteFrame(columns, rows)`: the first cell.
    pub fn new(columns: i32, rows: i32) -> Self {
        SpriteFrame::at(columns, rows, 0, 0)
    }

    /// `new SpriteFrame(columns, rows, currentColumn, currentRow)`.
    pub fn at(columns: i32, rows: i32, column: i32, row: i32) -> Self {
        SpriteFrame { columns, rows, column, row, padding: [2, 2] }
    }

    /// `GetSourceRectangle(texture)` (SpriteFrame.cs): the cell's size from integer division of the texture; the padding comes
    /// off the size unless the sheet has one column (or one row) only.
    pub fn source_rect(&self, tex: [u32; 2]) -> [i32; 4] {
        let num = tex[0] as i32 / self.columns;
        let num2 = tex[1] as i32 / self.rows;
        let pad_x = if self.columns != 1 { self.padding[0] } else { 0 };
        let pad_y = if self.rows != 1 { self.padding[1] } else { 0 };
        [self.column * num, self.row * num2, num - pad_x, num2 - pad_y]
    }
}

/// `Alignment.OffsetMultiplier` as the `(horizontal, vertical)` pair (the style module's `Alignment`).
fn offset_multiplier(a: Alignment) -> [f32; 2] {
    [a.horizontal, a.vertical]
}

/// The result of `Draw` and `DrawClamped`: whether the mouse is over the sprite (`DrawResult.IsMouseOver`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct DrawResult {
    pub is_mouse_over: bool,
}

/// `DrawClamped`'s out values: the result and `onScreen`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClampedOut {
    pub result: DrawResult,
    pub on_screen: bool,
}

/// `MapOverlayDrawContext` (the struct value of the constructor, its six fields; plus the per-frame mouse and screen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapOverlayDrawContext {
    pub map_position: [f32; 2],
    pub map_offset: [f32; 2],
    pub clipping_rect: Option<[i32; 4]>,
    pub map_scale: f32,
    pub draw_scale: f32,
    pub opacity: f32,
    /// `Main.MouseScreen`.
    pub mouse_screen: [f32; 2],
    /// `Main.screenWidth`, `Main.screenHeight`.
    pub screen: [i32; 2],
}

/// The `clampedSteps` of the screen border clamp (`GetClampedDrawRegion` and `DrawClamped` share it, the same branches and
/// order). Each step is `(dx, dy)`, applied to the rectangle in order; the next branch reads the moved rectangle. Returns the steps
/// (empty when the rectangle is on screen, which is `onScreen` for `DrawClamped`).
fn clamp_steps(rect: &mut [i32; 4], border: i32, screen: [i32; 2]) -> Vec<[i32; 2]> {
    let right = screen[0] - border;
    let bottom = screen[1] - border;
    let cx = (border + right) / 2;
    let cy = (border + bottom) / 2;
    let mut steps = Vec::new();
    let mut apply = |rect: &mut [i32; 4], dx: i32, dy: i32| {
        rect[0] -= dx;
        rect[1] -= dy;
        steps.push([dx, dy]);
    };
    if rect[0] < border {
        let dx = rect[0] - border;
        let dy = cs_int(dx as f32 / (rect[0] - cx) as f32 * (rect[1] - cy) as f32);
        apply(rect, dx, dy);
    } else if rect[0] + rect[2] > right {
        let dx = rect[0] + rect[2] - right;
        let dy = cs_int(dx as f32 / (rect[0] - cx) as f32 * (rect[1] - cy) as f32);
        apply(rect, dx, dy);
    }
    if rect[1] < border {
        let dy = rect[1] - border;
        let dx = cs_int(dy as f32 / (rect[1] - cy) as f32 * (rect[0] - cx) as f32);
        apply(rect, dx, dy);
    } else if rect[1] + rect[3] > bottom {
        let dy = rect[1] + rect[3] - bottom;
        let dx = cs_int(dy as f32 / (rect[1] - cy) as f32 * (rect[0] - cx) as f32);
        apply(rect, dx, dy);
    }
    steps
}

impl MapOverlayDrawContext {
    /// The map position of a world position: `(p - mapPosition) * mapScale + mapOffset`.
    fn to_screen(&self, p: [f32; 2]) -> [f32; 2] {
        [(p[0] - self.map_position[0]) * self.map_scale + self.map_offset[0], (p[1] - self.map_position[1]) * self.map_scale + self.map_offset[1]]
    }

    fn mouse_point(&self) -> [i32; 2] {
        to_point(self.mouse_screen)
    }

    fn opacity_color(&self, c: [u8; 4]) -> [u8; 4] {
        color_mul(c, self.opacity)
    }

    /// `Draw(texture, position, frame, alignment)`: the sprite at the map position with the draw scale; the clip culls it. Returns
    /// the mouse-over flag from the sprite's rectangle (the scaled size, from the position minus the scaled origin).
    pub fn draw(&self, batch: &mut UiBatch, tex: Tex, position: [f32; 2], frame: SpriteFrame, align: Alignment) -> Result<DrawResult, UiError> {
        if self.opacity == 0.0 {
            return Ok(DrawResult { is_mouse_over: false });
        }
        let mut pos = self.to_screen(position);
        if let Some(clip) = self.clipping_rect {
            if !rect_contains(clip, to_point(pos)) {
                return Ok(DrawResult { is_mouse_over: false });
            }
        }
        let src = frame.source_rect(tex.size);
        let om = offset_multiplier(align);
        let origin = [src[2] as f32 * om[0], src[3] as f32 * om[1]];
        let color = self.opacity_color(WHITE);
        batch.draw_at(tex.id, tex.size, Some(src), pos, color, 0.0, origin, [self.draw_scale, self.draw_scale], 0, 0.0)?;
        pos[0] -= origin[0] * self.draw_scale;
        pos[1] -= origin[1] * self.draw_scale;
        let r = [cs_int(pos[0]), cs_int(pos[1]), cs_int(src[2] as f32 * self.draw_scale), cs_int(src[3] as f32 * self.draw_scale)];
        Ok(DrawResult { is_mouse_over: rect_contains(r, self.mouse_point()) })
    }

    /// `Draw(texture, position, color, frame, scaleIfNotSelected, scaleIfSelected, alignment)`: a sprite that grows when hovered.
    /// It applies the context's clip too (C# 220), and its hover test uses the unscaled-by-hover rectangle (C# 229).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_colored(&self, batch: &mut UiBatch, tex: Tex, position: [f32; 2], color: [u8; 4], frame: SpriteFrame, scale_not_selected: f32, scale_selected: f32, align: Alignment) -> Result<DrawResult, UiError> {
        if self.opacity == 0.0 {
            return Ok(DrawResult { is_mouse_over: false });
        }
        let pos = self.to_screen(position);
        if let Some(clip) = self.clipping_rect {
            if !rect_contains(clip, to_point(pos)) {
                return Ok(DrawResult { is_mouse_over: false });
            }
        }
        let src = frame.source_rect(tex.size);
        let om = offset_multiplier(align);
        let origin = [src[2] as f32 * om[0], src[3] as f32 * om[1]];
        let num = self.draw_scale * scale_not_selected;
        let vector2 = [pos[0] - origin[0] * num, pos[1] - origin[1] * num];
        let r = [cs_int(vector2[0]), cs_int(vector2[1]), cs_int(src[2] as f32 * num), cs_int(src[3] as f32 * num)];
        let flag = rect_contains(r, self.mouse_point());
        let scale = if flag { self.draw_scale * scale_selected } else { num };
        batch.draw_at(tex.id, tex.size, Some(src), pos, self.opacity_color(color), 0.0, origin, [scale, scale], 0, 0.0)?;
        Ok(DrawResult { is_mouse_over: flag })
    }

    /// `GetUnclampedDrawRegion` (Map/MapOverlayDrawContext.cs 52-60): the rectangle the sprite covers, unclipped.
    pub fn unclamped_draw_region(&self, tex: Tex, position: [f32; 2], frame: SpriteFrame, scale: f32, align: Alignment) -> [i32; 4] {
        let pos = self.to_screen(position);
        let src = frame.source_rect(tex.size);
        let om = offset_multiplier(align);
        let num = self.draw_scale * scale;
        let v = [pos[0] - src[2] as f32 * om[0] * num, pos[1] - src[3] as f32 * om[1] * num];
        [cs_int(v[0]), cs_int(v[1]), cs_int(src[2] as f32 * num), cs_int(src[3] as f32 * num)]
    }

    /// `GetClampedDrawRegion` (lines 62-111): the unclamped rectangle moved onto the screen border (the clamp steps).
    pub fn clamped_draw_region(&self, tex: Tex, position: [f32; 2], frame: SpriteFrame, scale: f32, align: Alignment, border: i32) -> [i32; 4] {
        let mut rect = self.unclamped_draw_region(tex, position, frame, scale, align);
        clamp_steps(&mut rect, border, self.screen);
        rect
    }

    /// `DrawClamped` (lines 113-211): the sprite pinned to the screen border when it is off screen. A sprite that is off screen
    /// and not hovered also draws the off-screen arrow (`offscreen` cell (2, 1) of a 3 by 3 sheet) between the sprite and the
    /// screen border. Scales: `scale_not_selected` (on screen), `scale_selected` (hover), `scale_offscreen` (off screen).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_clamped(
        &self,
        batch: &mut UiBatch,
        tex: Tex,
        offscreen: Tex,
        position: [f32; 2],
        color: [u8; 4],
        frame: SpriteFrame,
        scale_not_selected: f32,
        scale_selected: f32,
        scale_offscreen: f32,
        align: Alignment,
        border: i32,
    ) -> Result<ClampedOut, UiError> {
        if self.opacity == 0.0 {
            return Ok(ClampedOut { result: DrawResult { is_mouse_over: false }, on_screen: true });
        }
        let pos = self.to_screen(position);
        let src = frame.source_rect(tex.size);
        let om = offset_multiplier(align);
        let vector = [src[2] as f32 * om[0], src[3] as f32 * om[1]];
        let num = self.draw_scale * scale_not_selected;
        let num2 = self.draw_scale * scale_offscreen;
        let v3 = [pos[0] - vector[0] * num, pos[1] - vector[1] * num];
        let mut rect = [cs_int(v3[0]), cs_int(v3[1]), cs_int(src[2] as f32 * num), cs_int(src[3] as f32 * num)];
        let steps = clamp_steps(&mut rect, border, self.screen);
        let on_screen = steps.is_empty();
        let mut vector2 = pos;
        for [dx, dy] in steps {
            vector2[0] -= dx as f32;
            vector2[1] -= dy as f32;
        }
        let flag = rect_contains(rect, self.mouse_point());
        let mut num23 = num;
        if !on_screen {
            num23 = num2;
            if flag {
                num23 *= scale_selected;
            }
        } else if flag {
            num23 = self.draw_scale * scale_selected;
        }
        if !on_screen && !flag {
            let cell = frame_rect(offscreen.size, 3, 3, 2, 1);
            // vector4 = position - vector2, the arrow's direction; Normalize as XNA does (1 / length, then multiply).
            let v4 = [pos[0] - vector2[0], pos[1] - vector2[1]];
            let rotation = v4[1].atan2(v4[0]);
            let len = (v4[0] * v4[0] + v4[1] * v4[1]).sqrt();
            let inv = 1.0 / len;
            let n = [v4[0] * inv, v4[1] * inv];
            let centre = [(rect[0] + rect[2] / 2) as f32, (rect[1] + rect[3] / 2) as f32];
            let k = (src[3] / 4) as f32 * num2;
            let position2 = [centre[0] + n[0] * k, centre[1] + n[1] * k];
            let origin = [0.0, cell[3] as f32 * 0.5];
            batch.draw_at(offscreen.id, offscreen.size, Some(cell), position2, self.opacity_color(WHITE), rotation, origin, [num2, num2], 0, 0.0)?;
        }
        batch.draw_at(tex.id, tex.size, Some(src), vector2, self.opacity_color(color), 0.0, vector, [num23, num23], 0, 0.0)?;
        Ok(ClampedOut { result: DrawResult { is_mouse_over: flag }, on_screen })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Assets;
    use trs_render::{Blend, SpriteSampler};

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add("Images/Map/Marker", 20, 20);
        a.add("Images/Map/Arrow", 30, 30);
        a.add("Images/Map/Pings", 20, 50);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn ctx(scale: f32, mouse: [f32; 2]) -> MapOverlayDrawContext {
        MapOverlayDrawContext {
            map_position: [100.0, 100.0],
            map_offset: [320.0, 240.0],
            clipping_rect: None,
            map_scale: scale,
            draw_scale: 1.0,
            opacity: 1.0,
            mouse_screen: mouse,
            screen: [800, 600],
        }
    }

    #[test]
    fn sprite_frame_pads_and_offsets_the_cell() {
        // A one-column sheet of 5 rows: no horizontal padding, vertical padding 2; row 2 starts at y 20.
        let f = SpriteFrame::at(1, 5, 0, 2);
        assert_eq!(f.source_rect([20, 50]), [0, 20, 20, 8]);
        // A single cell (1 by 1) keeps its whole size.
        assert_eq!(SpriteFrame::new(1, 1).source_rect([20, 20]), [0, 0, 20, 20]);
        // Two columns: the padding comes off both axes of each cell.
        assert_eq!(SpriteFrame::at(2, 1, 1, 0).source_rect([40, 20]), [20, 0, 18, 20]);
    }

    #[test]
    fn three_markers_at_three_zooms_on_screen() {
        // Map position (100, 100), offset (320, 240): a marker at world (110, 120) lands at (320 + 10 z, 240 + 20 z).
        let tex = assets().get("Images/Map/Marker");
        let mut b = begun();
        let zooms = [1.0_f32, 2.0, 0.5];
        for (i, z) in zooms.iter().enumerate() {
            let c = ctx(*z, [0.0, 0.0]);
            let r = c.draw(&mut b, tex, [110.0 + 10.0 * i as f32, 120.0], SpriteFrame::new(1, 1), Alignment::CENTER).unwrap();
            assert!(!r.is_mouse_over);
        }
        let s = b.sprites();
        assert_eq!(s.len(), 3);
        // The sprite's position is the screen point; the origin is the centre (10, 10) at scale 1.
        assert_eq!(s[0].dst[0], 330.0 + 0.0, "zoom 1: (110-100)*1+320");
        assert_eq!(s[0].dst[1], 260.0);
        assert_eq!(s[0].origin, [10.0, 10.0]);
        // Zoom 2 at world x 120: (120-100)*2 + 320 = 360.
        assert_eq!(s[1].dst[0], 360.0);
        assert_eq!(s[1].dst[1], 240.0 + 40.0);
        // Zoom 0.5 at world x 130: (130-100)*0.5 + 320 = 335.
        assert_eq!(s[2].dst[0], 335.0);
        assert_eq!(s[2].dst[1], 240.0 + 10.0);
    }

    #[test]
    fn hover_reports_the_mouse_over_the_sprite() {
        let tex = assets().get("Images/Map/Marker");
        let mut b = begun();
        // The marker at screen (330, 260), centred: its rectangle is x 320..340 (origin 10), so (325, 255) is over it.
        let over = ctx(1.0, [325.0, 255.0]).draw(&mut b, tex, [110.0, 120.0], SpriteFrame::new(1, 1), Alignment::CENTER).unwrap();
        assert!(over.is_mouse_over);
        let away = ctx(1.0, [500.0, 500.0]).draw(&mut b, tex, [110.0, 120.0], SpriteFrame::new(1, 1), Alignment::CENTER).unwrap();
        assert!(!away.is_mouse_over);
    }

    #[test]
    fn clip_and_zero_opacity_draw_nothing() {
        let tex = assets().get("Images/Map/Marker");
        let mut b = begun();
        let mut clipped = ctx(1.0, [0.0, 0.0]);
        clipped.clipping_rect = Some([0, 0, 100, 100]);
        let r = clipped.draw(&mut b, tex, [110.0, 120.0], SpriteFrame::new(1, 1), Alignment::CENTER).unwrap();
        assert_eq!(r, DrawResult::default());
        let mut faded = ctx(1.0, [0.0, 0.0]);
        faded.opacity = 0.0;
        faded.draw(&mut b, tex, [110.0, 120.0], SpriteFrame::new(1, 1), Alignment::CENTER).unwrap();
        assert!(b.sprites().is_empty(), "no sprite for the culled or the transparent draw");
    }

    #[test]
    fn clamped_marker_off_the_left_edge_moves_to_the_border_with_an_arrow() {
        // Screen 800 by 600, border 20. The marker at screen (-100, 300) with a 20 by 20 centred sprite: its rectangle is
        // (-110, 290, 20, 20). The left step is dx -130, dy = trunc(-130 / (-110 - 400) * (290 - 300)) = -2, so the
        // rectangle moves to (20, 292) and the drawn position to (30, 302).
        let a = assets();
        let tex = a.get("Images/Map/Marker");
        let arrow = a.get("Images/Map/Arrow");
        let mut b = begun();
        let mut c = ctx(1.0, [600.0, 500.0]);
        c.map_position = [0.0, 0.0];
        c.map_offset = [0.0, 0.0];
        let out = c
            .draw_clamped(&mut b, tex, arrow, [-100.0, 300.0], WHITE, SpriteFrame::new(1, 1), 1.0, 1.5, 0.5, Alignment::CENTER, 20)
            .unwrap();
        assert!(!out.on_screen);
        assert!(!out.result.is_mouse_over);
        let s = b.sprites();
        assert_eq!(s.len(), 2, "the arrow and the marker");
        // The marker is the last sprite: at the moved position, scaled by the off-screen scale 0.5.
        assert_eq!(s[1].dst[0], 30.0);
        assert_eq!(s[1].dst[1], 302.0);
        assert_eq!(s[1].dst[2], 10.0);
    }

    #[test]
    fn clamped_marker_on_screen_draws_one_sprite_and_matches_the_region() {
        let a = assets();
        let tex = a.get("Images/Map/Marker");
        let arrow = a.get("Images/Map/Arrow");
        let mut b = begun();
        let mut c = ctx(1.0, [0.0, 0.0]);
        c.map_position = [0.0, 0.0];
        c.map_offset = [0.0, 0.0];
        let out = c.draw_clamped(&mut b, tex, arrow, [400.0, 300.0], WHITE, SpriteFrame::new(1, 1), 1.0, 1.5, 0.5, Alignment::CENTER, 20).unwrap();
        assert!(out.on_screen);
        assert_eq!(b.sprites().len(), 1, "no arrow for a sprite on screen");
        assert_eq!(c.clamped_draw_region(tex, [400.0, 300.0], SpriteFrame::new(1, 1), 1.0, Alignment::CENTER, 20), [390, 290, 20, 20]);
        assert_eq!(c.unclamped_draw_region(tex, [400.0, 300.0], SpriteFrame::new(1, 1), 1.0, Alignment::CENTER), [390, 290, 20, 20]);
    }

    #[test]
    fn degenerate_casts_give_the_x86_integer() {
        // A zero denominator in the clamp gives an infinite or NaN quotient; its (int) cast is i32::MIN on x86 (not Rust's
        // saturation). Finite values truncate toward zero.
        assert_eq!(cs_int(f32::INFINITY), i32::MIN);
        assert_eq!(cs_int(f32::NAN), i32::MIN);
        assert_eq!(cs_int(-3.9), -3);
        assert_eq!(cs_int(3.9), 3);
    }
}
