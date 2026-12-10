//! Plan 69, 7g4 s3: `Terraria.Graphics.VertexStrip` (pristine VertexStrip.cs), the triangle strip a trail is drawn with.
//!
//! The builder keeps vanilla's vertex and index lists exactly: `PrepareStrip` and `PrepareStripWithProceduralPadding` fill
//! the vertex pairs (the two sides of the trail at each position, `AddVertexPair` with `uv.x` the progress, `uv.y` and `uv.z` the
//! distance between the sides), `PrepareIndices` makes the quads' triangles (6 indices per quad, 12 with backsides), and
//! `DrawTrail` draws them only with at least three vertices. [`VertexStrip::trail`] returns what `DrawTrail` would send, which
//! the strip check compares with vanilla's `DrawUserIndexedPrimitives` record (`{"strip":...}`, `DrawRecorder.Strip`).
//!
//! The arithmetic is the XNA/FNA one: `Vector2.Distance`, `Normalize`, `ToRotationVector2` (`Utils.ToRotationVector2`,
//! double cos and sin) and `ToRotation` are the helpers of `proj_draw_cases_a`; `MathHelper.WrapAngle` is
//! `IEEERemainder` on the double of the float 2 pi, then the range check of XNA.

use crate::bg_surface::ieee_remainder;
use crate::npc_draw::Rgba;
use crate::proj_draw_cases_a::{length, normalize, rot_vec, sub, to_rotation};

pub type V2 = [f32; 2];

/// One vertex of the strip: `CustomVertexInfo` (position, colour, texture coordinate).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripVertex {
    pub pos: V2,
    pub color: Rgba,
    pub uv: [f32; 3],
}

/// `MathHelper.WrapAngle` (XNA): `IEEERemainder(angle, 2 pi)` in double, then the range (-pi, pi].
pub fn wrap_angle(angle: f32) -> f32 {
    const TWO_PI: f32 = 6.283_185_5;
    const PI: f32 = std::f32::consts::PI;
    let mut a = ieee_remainder(angle as f64, TWO_PI as f64) as f32;
    if a <= -PI {
        a += TWO_PI;
    } else if a > PI {
        a -= TWO_PI;
    }
    a
}

fn is_zero(v: V2) -> bool {
    v[0] == 0.0 && v[1] == 0.0
}

fn add(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}

/// `Vector2.CatmullRom(value1, value2, value3, value4, amount)` (XNA).
fn catmull_rom(v1: V2, v2: V2, v3: V2, v4: V2, amount: f32) -> V2 {
    let a2 = amount * amount;
    let a3 = a2 * amount;
    let axis = |p1: f32, p2: f32, p3: f32, p4: f32| {
        0.5 * ((2.0 * p2) + (-p1 + p3) * amount + (2.0 * p1 - 5.0 * p2 + 4.0 * p3 - p4) * a2 + (-p1 + 3.0 * p2 - 3.0 * p3 + p4) * a3)
    };
    [axis(v1[0], v2[0], v3[0], v4[0]), axis(v1[1], v2[1], v3[1], v4[1])]
}

/// Vanilla's `VertexStrip` state: the vertex and index lists as `DrawTrail` sends them (the first `count` entries).
#[derive(Default)]
pub struct VertexStrip {
    vertices: Vec<StripVertex>,
    indices: Vec<i16>,
}

impl VertexStrip {
    pub fn new() -> Self {
        Self::default()
    }

    /// `Reset(expectedVertexCount)`: the counts go to zero (the capacity does not matter to the output).
    pub fn reset(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    /// `PrepareStrip(positions, rotations, colorFunction, widthFunction, offset, expectedVertexPairsAmount, includeBacksides)`.
    pub fn prepare_strip(
        &mut self,
        positions: &[V2],
        rotations: &[f32],
        color_fn: &dyn Fn(f32) -> Rgba,
        width_fn: &dyn Fn(f32) -> f32,
        offset: V2,
        expected_pairs: Option<usize>,
        include_backsides: bool,
    ) {
        let num = positions.len();
        self.reset();
        let num2 = expected_pairs.unwrap_or(num);
        for i in 0..num {
            if is_zero(positions[i]) {
                break;
            }
            let pos = add(positions[i], offset);
            let rot = wrap_angle(rotations[i]);
            let progress = i as f32 / (num2 as i32 - 1) as f32;
            self.add_vertex_pair_fn(color_fn, width_fn, pos, rot, progress);
        }
        self.prepare_indices(include_backsides);
    }

    /// `PrepareStripWithProceduralPadding(..., includeBacksides, tryStoppingOddBug = true)`: the positions are first
    /// padded with Catmull-Rom points where the rotation turns by at least 15 degrees between two positions.
    pub fn prepare_strip_procedural(
        &mut self,
        positions: &[V2],
        rotations: &[f32],
        color_fn: &dyn Fn(f32) -> Rgba,
        width_fn: &dyn Fn(f32) -> f32,
        offset: V2,
        include_backsides: bool,
    ) {
        let mut cache_pos: Vec<V2> = Vec::new();
        let mut cache_rot: Vec<f32> = Vec::new();
        for i in 0..positions.len() {
            if is_zero(positions[i]) {
                break;
            }
            let vector = positions[i];
            let num = wrap_angle(rotations[i]);
            cache_pos.push(vector);
            cache_rot.push(num);
            if i + 1 >= positions.len() || is_zero(positions[i + 1]) {
                continue;
            }
            let vector2 = positions[i + 1];
            let num2 = wrap_angle(rotations[i + 1]);
            let num3 = (wrap_angle(num2 - num).abs() / (std::f32::consts::PI / 12.0)) as i32;
            if num3 == 0 {
                continue;
            }
            let num4 = length(sub(vector, vector2));
            let rv = rot_vec(num);
            let value = [vector[0] + rv[0] * num4, vector[1] + rv[1] * num4];
            let rv2 = rot_vec(num2);
            let s = 0.0 - num4;
            let value2 = [vector2[0] + rv2[0] * s, vector2[1] + rv2[1] * s];
            let num5 = num3 + 2;
            let num6 = 1.0 / num5 as f32;
            let mut target = vector;
            let mut num7 = num6;
            while num7 < 1.0 {
                let vector3 = catmull_rom(value, vector, vector2, value2, num7);
                let mut num8 = wrap_angle(to_rotation(normalize(sub(target, vector3))));
                if num8.is_nan() {
                    num8 = *cache_rot.last().expect("cache");
                }
                cache_pos.push(vector3);
                cache_rot.push(num8);
                target = vector3;
                num7 += num6;
            }
        }
        self.reset();
        let count = cache_pos.len();
        for j in 0..count {
            if is_zero(cache_pos[j]) {
                break;
            }
            let pos = add(cache_pos[j], offset);
            let rot = cache_rot[j];
            let progress = j as f32 / (count as i32 - 1) as f32;
            self.add_vertex_pair_fn(color_fn, width_fn, pos, rot, progress);
        }
        self.prepare_indices(include_backsides);
    }

    /// `PrepareIndices(includeBacksides)`: the quads' triangles over the vertex pairs.
    pub fn prepare_indices(&mut self, include_backsides: bool) {
        let num = self.vertices.len() as i32 / 2 - 1;
        let num2 = 6 + if include_backsides { 6 } else { 0 };
        self.indices.clear();
        if num <= 0 {
            return;
        }
        self.indices.resize((num * num2) as usize, 0);
        for k in 0..num {
            let base = (k * num2) as usize;
            let n6 = (k * 2) as i16;
            let idx = &mut self.indices[base..base + num2 as usize];
            idx[0] = n6;
            idx[1] = n6 + 1;
            idx[2] = n6 + 2;
            idx[3] = n6 + 2;
            idx[4] = n6 + 1;
            idx[5] = n6 + 3;
            if include_backsides {
                idx[6] = n6 + 2;
                idx[7] = n6 + 1;
                idx[8] = n6;
                idx[9] = n6 + 2;
                idx[10] = n6 + 3;
                idx[11] = n6 + 1;
            }
        }
    }

    /// `AddVertexPair(colorFunction, widthFunction, pos, rot, progressOnStrip)`: the two sides, `width` either way from the
    /// position, perpendicular to `rot`.
    fn add_vertex_pair_fn(&mut self, color_fn: &dyn Fn(f32) -> Rgba, width_fn: &dyn Fn(f32) -> f32, pos: V2, rot: f32, progress: f32) {
        let color = color_fn(progress);
        let width = width_fn(progress);
        let rv = rot_vec(wrap_angle(rot - std::f32::consts::FRAC_PI_2));
        let v = [rv[0] * width, rv[1] * width];
        self.add_vertex_pair(add(pos, v), sub(pos, v), progress, color);
    }

    /// `AddVertexPair(Vector2 a, Vector2 b, float uv_x, Color vertexColor)`: the texture coordinates are (uv_x, length, length)
    /// on `a` and (uv_x, 0, length) on `b`.
    pub fn add_vertex_pair(&mut self, a: V2, b: V2, uv_x: f32, color: Rgba) {
        let num = length(sub(a, b));
        self.vertices.push(StripVertex { pos: a, color, uv: [uv_x, num, num] });
        self.vertices.push(StripVertex { pos: b, color, uv: [uv_x, 0.0, num] });
    }

    /// What `DrawTrail` sends: the vertices and the indices, when there are at least three vertices (else nothing is drawn).
    pub fn trail(&self) -> Option<(&[StripVertex], &[i16])> {
        if self.vertices.len() >= 3 {
            Some((&self.vertices, &self.indices))
        } else {
            None
        }
    }
}
