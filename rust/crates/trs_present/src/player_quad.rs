//! Plan 69 (7e3): the player's draw cache as quads. `DrawData` (vanilla `DataStructures/DrawData.cs`) and the sprite buffer's
//! `Draw` overloads that `DrawData.Draw(SpriteDrawBuffer)` calls (`DataStructures/SpriteDrawBuffer.cs`), ported literally: the
//! same float operations in the same order, so the four vertices (position, colour, texture coordinate) equal the probe's
//! `{"buf"}` records bit for bit.
//!
//! Only the vertex math is here. The texture is named by its asset path and size (`Tex`); the sizes come from the layer
//! environment (`player_body::LayerEnv`), which the client fills from its assets and the checker from the record.

use crate::player_colour::Rgba;

/// A texture as the draw sees it: its asset path (the record's `tex`) and its size in pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tex {
    pub name: String,
    pub w: i32,
    pub h: i32,
}

/// `SpriteEffects` bits: `FlipHorizontally` = 1, `FlipVertically` = 2.
pub const FLIP_H: u8 = 1;
pub const FLIP_V: u8 = 2;

/// `Terraria.DataStructures.DrawData`: the fields the player layers set and the sprite buffer reads.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawData {
    /// `texture` (`None` is a null texture: the draw cache skips it when it renders).
    pub texture: Option<Tex>,
    pub position: [f32; 2],
    /// `destinationRectangle` (x, y, w, h), used when `use_destination` is set.
    pub destination: [i32; 4],
    pub use_destination: bool,
    /// `sourceRect` (`None` is the whole texture, `texture.Frame()` is not applied here: the buffer uses the texture size).
    pub source: Option<[i32; 4]>,
    pub color: Rgba,
    pub rotation: f32,
    pub origin: [f32; 2],
    /// `scale` (a `Vector2`).
    pub scale: [f32; 2],
    pub effect: u8,
    /// `shader`: the packed shader id (0 = none; dyes are 7g).
    pub shader: i32,
    pub ignore_player_rotation: bool,
}

impl DrawData {
    /// `new DrawData(texture, position, sourceRect, color)`: rotation 0, origin zero, scale one, no effect.
    pub fn new4(texture: Option<Tex>, position: [f32; 2], source: Option<[i32; 4]>, color: Rgba) -> Self {
        DrawData {
            texture,
            position,
            destination: [0; 4],
            use_destination: false,
            source,
            color,
            rotation: 0f32,
            origin: [0f32; 2],
            scale: [1f32; 2],
            effect: 0,
            shader: 0,
            ignore_player_rotation: false,
        }
    }

    /// `new DrawData(texture, position, sourceRect, color, rotation, origin, float scale, effect)`: the scale is `(s, s)`.
    pub fn new8(texture: Option<Tex>, position: [f32; 2], source: Option<[i32; 4]>, color: Rgba, rotation: f32, origin: [f32; 2], scale: f32, effect: u8) -> Self {
        DrawData { scale: [scale, scale], ..Self::new4(texture, position, source, color) }
            .with_rotation(rotation, origin, effect)
    }

    /// `new DrawData(texture, position, sourceRect, color, rotation, origin, Vector2 scale, effect)`.
    pub fn new_v(texture: Option<Tex>, position: [f32; 2], source: Option<[i32; 4]>, color: Rgba, rotation: f32, origin: [f32; 2], scale: [f32; 2], effect: u8) -> Self {
        DrawData { scale, ..Self::new4(texture, position, source, color) }.with_rotation(rotation, origin, effect)
    }

    fn with_rotation(self, rotation: f32, origin: [f32; 2], effect: u8) -> Self {
        DrawData { rotation, origin, effect, ..self }
    }

    /// `DrawData.Draw(SpriteDrawBuffer)`: queues the quad; `None` when the texture is null.
    pub fn quad(&self) -> Option<Quad> {
        let tex = self.texture.as_ref()?;
        Some(if self.use_destination {
            let d = self.destination;
            queue_vector4(
                tex,
                [d[0] as f32, d[1] as f32, d[2] as f32, d[3] as f32],
                self.source,
                self.color,
                self.rotation,
                self.origin,
                self.effect,
            )
        } else {
            // SpriteDrawBuffer.Draw(texture, position, source, colors, rotation, origin, Vector2 scale, effects)
            let (z, w) = match self.source {
                Some(s) => (s[2] as f32 * self.scale[0], s[3] as f32 * self.scale[1]),
                None => (tex.w as f32 * self.scale[0], tex.h as f32 * self.scale[1]),
            };
            queue_vector4(
                tex,
                [self.position[0], self.position[1], z, w],
                self.source,
                self.color,
                self.rotation,
                self.origin,
                self.effect,
            )
        })
    }
}

/// One vertex: `VertexPositionColorTexture`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub color: Rgba,
    pub uv: [f32; 2],
}

/// One queued sprite: its texture and its four vertices in the buffer's order (top-left, top-right, bottom-left, bottom-right).
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    pub tex: String,
    pub w: i32,
    pub h: i32,
    pub v: [Vertex; 4],
}

/// `SpriteDrawBuffer.Draw(texture, Vector4 destination, Rectangle? source, colors, rotation, origin, effect)` (depth 0).
fn queue_vector4(tex: &Tex, dst: [f32; 4], source: Option<[i32; 4]>, color: Rgba, rotation: f32, origin: [f32; 2], effect: u8) -> Quad {
    let (sx, sy, sz, sw) = match source {
        Some(s) => (s[0] as f32, s[1] as f32, s[2] as f32, s[3] as f32),
        None => (0f32, 0f32, tex.w as f32, tex.h as f32),
    };
    let tw = tex.w as f32;
    let th = tex.h as f32;
    let mut tl = [sx / tw, sy / th];
    let mut br = [(sx + sz) / tw, (sy + sw) / th];
    if effect & FLIP_V != 0 {
        let y = br[1];
        br[1] = tl[1];
        tl[1] = y;
    }
    if effect & FLIP_H != 0 {
        let x = br[0];
        br[0] = tl[0];
        tl[0] = x;
    }
    queue_sprite(dst, [-origin[0], -origin[1]], color, [sx, sy, sz, sw], tl, br, tex, 0f32, rotation)
}

/// `SpriteDrawBuffer.QueueSprite`: the four vertices of a sprite. `origin` is already negated, as the caller passes it.
#[allow(clippy::too_many_arguments)]
fn queue_sprite(
    dst: [f32; 4],
    origin: [f32; 2],
    color: Rgba,
    source: [f32; 4],
    tl: [f32; 2],
    br: [f32; 2],
    tex: &Tex,
    depth: f32,
    rotation: f32,
) -> Quad {
    let num = origin[0] / source[2];
    let num2 = origin[1] / source[3];
    let x = dst[0];
    let y = dst[1];
    let z = dst[2];
    let w = dst[3];
    let num3 = num * z;
    let num4 = num2 * w;
    let (num5, num6) = if rotation != 0f32 {
        ((rotation as f64).cos() as f32, (rotation as f64).sin() as f32)
    } else {
        (1f32, 0f32)
    };
    let v = [
        Vertex {
            pos: [x + num3 * num5 - num4 * num6, y + num3 * num6 + num4 * num5, depth],
            color,
            uv: tl,
        },
        Vertex {
            pos: [x + (num3 + z) * num5 - num4 * num6, y + (num3 + z) * num6 + num4 * num5, depth],
            color,
            uv: [br[0], tl[1]],
        },
        Vertex {
            pos: [x + num3 * num5 - (num4 + w) * num6, y + num3 * num6 + (num4 + w) * num5, depth],
            color,
            uv: [tl[0], br[1]],
        },
        Vertex {
            pos: [x + (num3 + z) * num5 - (num4 + w) * num6, y + (num3 + z) * num6 + (num4 + w) * num5, depth],
            color,
            uv: br,
        },
    ];
    Quad { tex: tex.name.clone(), w: tex.w, h: tex.h, v }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tex(name: &str, w: i32, h: i32) -> Tex {
        Tex { name: name.into(), w, h }
    }

    const WHITE: Rgba = Rgba { r: 255, g: 255, b: 255, a: 255 };

    #[test]
    fn plain_draw_at_origin_is_the_source_rectangle() {
        // position (10, 20), source (0, 0, 4, 2), no origin, no rotation: the top-left vertex is the position.
        let d = DrawData::new4(Some(tex("t", 8, 8)), [10.0, 20.0], Some([0, 0, 4, 2]), WHITE);
        let q = d.quad().unwrap();
        assert_eq!(q.v[0].pos, [10.0, 20.0, 0.0]);
        assert_eq!(q.v[3].pos, [14.0, 22.0, 0.0]);
        assert_eq!(q.v[0].uv, [0.0, 0.0]);
        assert_eq!(q.v[3].uv, [0.5, 0.25]);
        assert_eq!(q.v[1].uv, [0.5, 0.0]);
        assert_eq!(q.v[2].uv, [0.0, 0.25]);
        assert_eq!((q.w, q.h), (8, 8));
    }

    #[test]
    fn origin_moves_the_sprite_back() {
        // origin (1, 1) is subtracted from the position through the negated origin: the top-left is (9, 19).
        let d = DrawData::new8(Some(tex("t", 8, 8)), [10.0, 20.0], Some([0, 0, 4, 2]), WHITE, 0.0, [1.0, 1.0], 1.0, 0);
        let q = d.quad().unwrap();
        assert_eq!(q.v[0].pos[0], 9.0);
        assert_eq!(q.v[0].pos[1], 19.0);
    }

    #[test]
    fn horizontal_flip_swaps_the_u_coordinates() {
        let d = DrawData::new8(Some(tex("t", 8, 8)), [0.0, 0.0], Some([0, 0, 4, 4]), WHITE, 0.0, [0.0, 0.0], 1.0, FLIP_H);
        let q = d.quad().unwrap();
        assert_eq!(q.v[0].uv[0], 0.5);
        assert_eq!(q.v[1].uv[0], 0.0);
    }

    #[test]
    fn null_texture_queues_nothing() {
        let d = DrawData::new4(None, [0.0, 0.0], None, WHITE);
        assert!(d.quad().is_none());
    }
}
