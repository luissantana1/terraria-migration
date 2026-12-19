//! An offscreen render target on the CPU (plan 72, 10a.9 leftovers round 4, item 2).
//!
//! Vanilla draws some UI pieces into a `RenderTarget2D` first and then uses the target as a texture: the map's player heads
//! (`PlayerHeadDrawRenderTargetContent`, `MapHeadRenderer`) and its outlined town and boss heads (`OutlinedDrawRenderTargetContent`),
//! both `AnOutlinedDrawRenderTargetContent` (the pristine class: a helper target with the content, then a target with the helper
//! drawn at the offsets of the outline in black and in the border colour through the `ColorOnly` pass, then the helper itself).
//!
//! This module is that facility without a GPU: [`RenderTarget`] is a premultiplied RGBA8 image, [`RenderTarget::render`] draws a
//! list of [`TargetDraw`]s into it as XNA's `SpriteBatch` would (point sampling, `BlendState.AlphaBlend`), and
//! [`RenderTarget::to_texture_data`] gives the pixels the renderer takes as a texture ([`crate::Renderer::add_texture`] and
//! [`crate::Renderer::update_texture`]). The existing sprite path is untouched: nothing here is called by the renderer.
//!
//! The pixel-shader step is a closure ([`TargetShader::Custom`]) so this crate stays free of the dye tables; `ColorOnly` (the one
//! pass the outline needs) is built in: `PixelShader.xnb` pass 1, `texld r0, t0, s0; mul r0, r0.w, v0` (plan 72-10a4-shaders.md).
//!
//! Rasterisation. A pixel is covered when its centre, mapped back through the draw's transform, falls inside the source
//! rectangle; its texel is the point sample there (`SamplerState.PointClamp`). For the whole-pixel draws the heads use (no
//! rotation, integer positions and unit scale) this is the exact copy the GPU makes. For a fractional position or a rotation the
//! GPU's fill rule on the quad's edges can differ from this by a pixel on the border: an accepted difference of the CPU path.

use crate::TextureData;

/// A texture on the CPU: premultiplied RGBA8 rows from the top (what [`crate::TextureData::rgba`] holds, without the padding).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CpuTexture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl CpuTexture {
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        assert_eq!(rgba.len(), (width * height * 4) as usize, "a CpuTexture holds width * height RGBA texels");
        Self { width, height, rgba }
    }

    /// The texel at (x, y); transparent black outside the texture.
    pub fn texel(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return [0; 4];
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }
}

/// What a custom pixel pass is given for one covered pixel.
#[derive(Clone, Copy, Debug)]
pub struct TexelIn {
    /// The sampled texel, premultiplied, 0..1.
    pub texel: [f32; 4],
    /// The vertex colour (`v0`), 0..1.
    pub color: [f32; 4],
    /// The texture coordinate over the whole texture (0..1), as the sprite batch writes it.
    pub uv: [f32; 2],
}

/// The pixel pass of a draw.
#[derive(Clone, Copy)]
pub enum TargetShader<'a> {
    /// `PixelShader.xnb` pass 0 (`Default`), the plain sprite: `texel * colour`.
    Plain,
    /// Pass 1 (`ColorOnly`): `colour * texel.a`.
    ColorOnly,
    /// Any other pass (the armour and hair dyes of the heads): the closure returns the pixel in 0..1.
    Custom(&'a dyn Fn(&TexelIn) -> [f32; 4]),
}

/// One `SpriteBatch.Draw(texture, position, sourceRectangle, color, rotation, origin, scale, effects)`.
#[derive(Clone, Copy)]
pub struct TargetDraw<'a> {
    pub texture: &'a CpuTexture,
    /// The source rectangle (x, y, w, h) in texels.
    pub src: [i32; 4],
    /// The point the origin lands on.
    pub position: [f32; 2],
    /// The rotation and scale centre in source texels from the source rectangle's top left.
    pub origin: [f32; 2],
    pub scale: [f32; 2],
    /// Radians, clockwise on screen.
    pub rotation: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    /// XNA `Color` bytes, multiplied as they are.
    pub color: [u8; 4],
    pub shader: TargetShader<'a>,
}

impl<'a> TargetDraw<'a> {
    /// The whole texture at `position`, untinted, unrotated, unscaled, plain pass.
    pub fn whole(texture: &'a CpuTexture, position: [f32; 2]) -> Self {
        Self {
            texture,
            src: [0, 0, texture.width as i32, texture.height as i32],
            position,
            origin: [0.0; 2],
            scale: [1.0; 2],
            rotation: 0.0,
            flip_x: false,
            flip_y: false,
            color: [255; 4],
            shader: TargetShader::Plain,
        }
    }
}

/// A render target: a premultiplied RGBA8 image that starts transparent (`device.Clear(Color.Transparent)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderTarget {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl RenderTarget {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, rgba: vec![0; (width * height * 4) as usize] }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// `device.Clear(Color.Transparent)`.
    pub fn clear(&mut self) {
        self.rgba.fill(0);
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    pub fn pixels(&self) -> &[u8] {
        &self.rgba
    }

    /// The target as a texture, to draw it into another target (the outline pass reads the helper target this way).
    pub fn as_texture(&self) -> CpuTexture {
        CpuTexture { width: self.width, height: self.height, rgba: self.rgba.clone() }
    }

    /// The target as the renderer takes a texture: `pad` pixels of extruded border on every side (the atlas pad), rows from the top.
    pub fn to_texture_data(&self, pad: u32) -> TextureData {
        let (w, h) = (self.width + 2 * pad, self.height + 2 * pad);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            let sy = (y as i64 - pad as i64).clamp(0, self.height as i64 - 1) as u32;
            for x in 0..w {
                let sx = (x as i64 - pad as i64).clamp(0, self.width as i64 - 1) as u32;
                let p = self.pixel(sx, sy);
                let i = ((y * w + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&p);
            }
        }
        TextureData { width: w, height: h, pad, rgba }
    }

    /// Draws a list in order (`SpriteSortMode.Immediate`, `BlendState.AlphaBlend`, `SamplerState.PointClamp`).
    pub fn render(&mut self, list: &[TargetDraw<'_>]) {
        for d in list {
            self.draw(d);
        }
    }

    /// One sprite. A source rectangle with no area draws nothing.
    pub fn draw(&mut self, d: &TargetDraw<'_>) {
        let [sx, sy, sw, sh] = d.src;
        if sw <= 0 || sh <= 0 || d.scale[0] == 0.0 || d.scale[1] == 0.0 {
            return;
        }
        let (swf, shf) = (sw as f32, sh as f32);
        let (sin, cos) = d.rotation.sin_cos();
        // The quad's corners, to bound the pixels to visit: local = (corner * size - origin) * scale, turned and moved.
        let mut min = [f32::MAX; 2];
        let mut max = [f32::MIN; 2];
        for (cx, cy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let lx = (cx * swf - d.origin[0]) * d.scale[0];
            let ly = (cy * shf - d.origin[1]) * d.scale[1];
            let x = lx * cos - ly * sin + d.position[0];
            let y = lx * sin + ly * cos + d.position[1];
            min = [min[0].min(x), min[1].min(y)];
            max = [max[0].max(x), max[1].max(y)];
        }
        let x0 = (min[0].floor() as i32).max(0);
        let y0 = (min[1].floor() as i32).max(0);
        let x1 = (max[0].ceil() as i32).min(self.width as i32);
        let y1 = (max[1].ceil() as i32).min(self.height as i32);
        let tint = d.color.map(|c| c as f32 / 255.0);
        for py in y0..y1 {
            for px in x0..x1 {
                // The pixel centre, back through the transform (turn by -rotation, undo the scale, add the origin).
                let (dx, dy) = (px as f32 + 0.5 - d.position[0], py as f32 + 0.5 - d.position[1]);
                let lx = dx * cos + dy * sin;
                let ly = -dx * sin + dy * cos;
                let mut u = lx / d.scale[0] + d.origin[0];
                let mut v = ly / d.scale[1] + d.origin[1];
                if u < 0.0 || v < 0.0 || u >= swf || v >= shf {
                    continue;
                }
                if d.flip_x {
                    u = swf - u;
                }
                if d.flip_y {
                    v = shf - v;
                }
                let (tx, ty) = (sx + (u.floor() as i32).clamp(0, sw - 1), sy + (v.floor() as i32).clamp(0, sh - 1));
                let t = d.texture.texel(tx, ty).map(|c| c as f32 / 255.0);
                let out = match d.shader {
                    TargetShader::Plain => [t[0] * tint[0], t[1] * tint[1], t[2] * tint[2], t[3] * tint[3]],
                    TargetShader::ColorOnly => [tint[0] * t[3], tint[1] * t[3], tint[2] * t[3], tint[3] * t[3]],
                    TargetShader::Custom(f) => {
                        let uv = [(tx as f32 + 0.5) / d.texture.width as f32, (ty as f32 + 0.5) / d.texture.height as f32];
                        f(&TexelIn { texel: t, color: tint, uv })
                    }
                };
                let i = ((py as u32 * self.width + px as u32) * 4) as usize;
                let inv = 1.0 - out[3];
                for k in 0..4 {
                    let dst = self.rgba[i + k] as f32 / 255.0;
                    self.rgba[i + k] = ((out[k] + dst * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// `AnOutlinedDrawRenderTargetContent.HandleUseRequest` (pristine `GameContent/AnOutlinedDrawRenderTargetContent.cs`) over a finished
/// content target (vanilla's `_helperTarget`, drawn with `DrawTheContent`): a new target of the same size, cleared, then
/// 1. the helper at every offset (i, j), i and j in steps of 2 from -4 to 4 with |i| + |j| = 4, in `Color.Black` through `ColorOnly`;
/// 2. the helper at every offset with |i| + |j| = 2 (steps of 2 from -2 to 2), in `border` through `ColorOnly`;
/// 3. the helper at (0, 0) in `Color.White` through the plain pass.
/// The loops run `i` outermost and `j` inside, from the negative end, as vanilla's do.
pub fn outline(helper: &RenderTarget, border: [u8; 4]) -> RenderTarget {
    let tex = helper.as_texture();
    let mut out = RenderTarget::new(helper.width, helper.height);
    let step: i32 = 2;
    for (reach, colour) in [(step * 2, [0u8, 0, 0, 255]), (step, border)] {
        let mut i = -reach;
        while i <= reach {
            let mut j = -reach;
            while j <= reach {
                if i.abs() + j.abs() == reach {
                    out.draw(&TargetDraw { color: colour, shader: TargetShader::ColorOnly, ..TargetDraw::whole(&tex, [i as f32, j as f32]) });
                }
                j += step;
            }
            i += step;
        }
    }
    out.draw(&TargetDraw::whole(&tex, [0.0, 0.0]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tex2(px: [[u8; 4]; 4]) -> CpuTexture {
        CpuTexture::new(2, 2, px.iter().flatten().copied().collect())
    }

    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const WHITE: [u8; 4] = [255; 4];

    /// A whole-pixel draw is a copy: the four texels land at the position, the rest stays transparent.
    #[test]
    fn a_whole_pixel_draw_copies_the_texels() {
        let t = tex2([RED, GREEN, BLUE, WHITE]);
        let mut r = RenderTarget::new(4, 4);
        r.draw(&TargetDraw::whole(&t, [1.0, 2.0]));
        assert_eq!(r.pixel(1, 2), RED);
        assert_eq!(r.pixel(2, 2), GREEN);
        assert_eq!(r.pixel(1, 3), BLUE);
        assert_eq!(r.pixel(2, 3), WHITE);
        assert_eq!(r.pixel(0, 0), [0; 4]);
        assert_eq!(r.pixel(3, 3), [0; 4]);
    }

    /// Flips mirror the texels in the quad (the geometry stays).
    #[test]
    fn flips_mirror_the_texels() {
        let t = tex2([RED, GREEN, BLUE, WHITE]);
        let mut r = RenderTarget::new(2, 2);
        r.draw(&TargetDraw { flip_x: true, ..TargetDraw::whole(&t, [0.0, 0.0]) });
        assert_eq!((r.pixel(0, 0), r.pixel(1, 0)), (GREEN, RED));
        let mut r = RenderTarget::new(2, 2);
        r.draw(&TargetDraw { flip_y: true, ..TargetDraw::whole(&t, [0.0, 0.0]) });
        assert_eq!((r.pixel(0, 0), r.pixel(0, 1)), (BLUE, RED));
    }

    /// A scale of 2 makes each texel a 2 by 2 block (point sampling); a scale of 2 about an origin keeps the origin put.
    #[test]
    fn scale_makes_blocks_and_keeps_the_origin() {
        let t = tex2([RED, GREEN, BLUE, WHITE]);
        let mut r = RenderTarget::new(8, 8);
        r.draw(&TargetDraw { scale: [2.0, 2.0], origin: [1.0, 1.0], ..TargetDraw::whole(&t, [4.0, 4.0]) });
        // Source (1, 1) is the origin: the quad spans 2..6 on both axes; texel (0,0) covers 2..4, (1,1) covers 4..6.
        assert_eq!(r.pixel(2, 2), RED);
        assert_eq!(r.pixel(3, 3), RED);
        assert_eq!(r.pixel(4, 2), GREEN);
        assert_eq!(r.pixel(2, 5), BLUE);
        assert_eq!(r.pixel(5, 5), WHITE);
        assert_eq!(r.pixel(1, 1), [0; 4]);
        assert_eq!(r.pixel(6, 6), [0; 4]);
    }

    /// A quarter turn clockwise about the top-left corner: texel (x, y) of the quad lands at (-y, x) from the position.
    #[test]
    fn a_quarter_turn_is_clockwise_on_screen() {
        let t = tex2([RED, GREEN, BLUE, WHITE]);
        let mut r = RenderTarget::new(4, 4);
        r.draw(&TargetDraw { rotation: std::f32::consts::FRAC_PI_2, ..TargetDraw::whole(&t, [2.0, 0.0]) });
        // RED (0,0) -> pixel (1, 0); GREEN (1,0) -> (1, 1); BLUE (0,1) -> (0, 0); WHITE (1,1) -> (0, 1).
        assert_eq!(r.pixel(1, 0), RED);
        assert_eq!(r.pixel(1, 1), GREEN);
        assert_eq!(r.pixel(0, 0), BLUE);
        assert_eq!(r.pixel(0, 1), WHITE);
    }

    /// Alpha blending is premultiplied over: half-covering white (128/255) over opaque red leaves red + white * 128/255 per
    /// channel... the source is already premultiplied: out = src + dst * (1 - src.a).
    #[test]
    fn blending_is_premultiplied_over() {
        let half = CpuTexture::new(1, 1, vec![128, 128, 128, 128]);
        let red = CpuTexture::new(1, 1, RED.to_vec());
        let mut r = RenderTarget::new(1, 1);
        r.draw(&TargetDraw::whole(&red, [0.0, 0.0]));
        r.draw(&TargetDraw::whole(&half, [0.0, 0.0]));
        // r: 128/255 + 1 * (1 - 128/255) = 1.0 -> 255; g: 128/255 + 0 = 128; b: 128; a: 128/255 + (1 - 128/255) = 255.
        assert_eq!(r.pixel(0, 0), [255, 128, 128, 255]);
    }

    /// A tint multiplies every channel as it is (XNA `Color` bytes): (128, 255, 0, 255) on white gives (128, 255, 0, 255).
    #[test]
    fn the_tint_multiplies_the_texel() {
        let w = CpuTexture::new(1, 1, WHITE.to_vec());
        let mut r = RenderTarget::new(1, 1);
        r.draw(&TargetDraw { color: [128, 255, 0, 255], ..TargetDraw::whole(&w, [0.0, 0.0]) });
        assert_eq!(r.pixel(0, 0), [128, 255, 0, 255]);
    }

    /// `ColorOnly` (pass 1: `mul r0, r0.w, v0`): the colour times the texel's alpha, the texel's own colour ignored.
    #[test]
    fn color_only_is_the_colour_times_the_texel_alpha() {
        // A texel of alpha 128 (premultiplied white 128): red (255, 0, 0, 255) gives (128, 0, 0, 128).
        let t = CpuTexture::new(1, 1, vec![128, 128, 128, 128]);
        let mut r = RenderTarget::new(1, 1);
        r.draw(&TargetDraw { color: RED, shader: TargetShader::ColorOnly, ..TargetDraw::whole(&t, [0.0, 0.0]) });
        assert_eq!(r.pixel(0, 0), [128, 0, 0, 128]);
        // An opaque black colour (Color.Black): alpha 255 * 128/255 = 128, colour 0.
        let mut r = RenderTarget::new(1, 1);
        r.draw(&TargetDraw { color: [0, 0, 0, 255], shader: TargetShader::ColorOnly, ..TargetDraw::whole(&t, [0.0, 0.0]) });
        assert_eq!(r.pixel(0, 0), [0, 0, 0, 128]);
    }

    /// A custom pass sees the texel, the colour and the whole-texture coordinate.
    #[test]
    fn a_custom_pass_gets_the_texel_and_uv() {
        let t = tex2([RED, GREEN, BLUE, WHITE]);
        let pass = |i: &TexelIn| [i.uv[0], i.uv[1], i.texel[3], 1.0];
        let mut r = RenderTarget::new(2, 2);
        r.draw(&TargetDraw { shader: TargetShader::Custom(&pass), ..TargetDraw::whole(&t, [0.0, 0.0]) });
        // The texel (1, 0) has uv ((1 + 0.5) / 2, 0.5 / 2) = (0.75, 0.25): bytes 191 (190.5 rounds up) and 64 (63.75).
        assert_eq!(r.pixel(1, 0), [191, 64, 255, 255]);
    }

    /// The outline of a single opaque white texel at (10, 10) of an 84 by 84 target with a blue border: black at the offsets with
    /// |i| + |j| = 4 (steps of 2), blue at |i| + |j| = 2, white in the middle; nothing elsewhere.
    #[test]
    fn the_outline_rings_are_black_then_the_border_then_the_content() {
        let mut helper = RenderTarget::new(84, 84);
        let one = CpuTexture::new(1, 1, WHITE.to_vec());
        helper.draw(&TargetDraw::whole(&one, [10.0, 10.0]));
        let out = outline(&helper, BLUE);
        let at = |dx: i32, dy: i32| out.pixel((10 + dx) as u32, (10 + dy) as u32);
        assert_eq!(at(0, 0), WHITE);
        for (dx, dy) in [(2, 0), (-2, 0), (0, 2), (0, -2)] {
            assert_eq!(at(dx, dy), BLUE, "border ring at ({dx}, {dy})");
        }
        for (dx, dy) in [(4, 0), (-4, 0), (0, 4), (0, -4), (2, 2), (2, -2), (-2, 2), (-2, -2)] {
            assert_eq!(at(dx, dy), [0, 0, 0, 255], "black ring at ({dx}, {dy})");
        }
        // The odd offsets and the far corners stay transparent.
        assert_eq!(at(1, 0), [0; 4]);
        assert_eq!(at(4, 2), [0; 4]);
        assert_eq!(at(3, 3), [0; 4]);
        let painted = out.pixels().chunks(4).filter(|p| p[3] != 0).count();
        assert_eq!(painted, 1 + 4 + 8);
    }

    /// A transparent border draws nothing in the inner ring (alpha 0 times the texel), the black ring stays.
    #[test]
    fn a_transparent_border_leaves_the_inner_ring_empty() {
        let mut helper = RenderTarget::new(20, 20);
        let one = CpuTexture::new(1, 1, WHITE.to_vec());
        helper.draw(&TargetDraw::whole(&one, [10.0, 10.0]));
        let out = outline(&helper, [0; 4]);
        assert_eq!(out.pixel(12, 10), [0; 4]);
        assert_eq!(out.pixel(14, 10), [0, 0, 0, 255]);
    }

    /// The texture data has the pad pixels extruded from the edge and keeps the rows from the top.
    #[test]
    fn the_texture_data_extrudes_the_edge() {
        let mut r = RenderTarget::new(2, 1);
        let t = CpuTexture::new(2, 1, vec![1, 2, 3, 255, 4, 5, 6, 255]);
        r.draw(&TargetDraw::whole(&t, [0.0, 0.0]));
        let d = r.to_texture_data(1);
        assert_eq!((d.width, d.height, d.pad), (4, 3, 1));
        let px = |x: usize, y: usize| d.rgba[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4].to_vec();
        assert_eq!(px(0, 0), vec![1, 2, 3, 255]);
        assert_eq!(px(1, 1), vec![1, 2, 3, 255]);
        assert_eq!(px(3, 2), vec![4, 5, 6, 255]);
    }
}
