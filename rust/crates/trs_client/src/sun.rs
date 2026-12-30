//! The sun over the world (plan 80, V-10): the flare it throws on the lens (`NextHorizonRenderer.DrawLensFlare`), its light behind the leaves
//! (`NextNatureRenderer`), and how much of it the ground hides. The original counts the pixels left free around the sun; here the tiles and
//! walls before it are asked.

use trs_present::misc_draw::MiscParams;
use trs_present::npc_draw::hsl_to_rgb;
use trs_render::{MiscS0, MiscVertex, Renderer, ShaderId, Sprite, TextureId};
use trs_world::draw::TreeDraw;
use trs_world::light::sky::SkyInputs;
use trs_world::World;

use crate::background::BgMisc;
use crate::content::Content;

/// The most pieces lit in a frame; the others are drawn plain (the renderer takes 1024 such draws in all).
const PIECES: usize = 700;
/// The sun's colour (`HorizonHelper.GetCelestialBodyColors`).
const SUN: [u8; 4] = [255, 246, 204, 255];

fn remap(v: f32, from: f32, to: f32, a: f32, b: f32) -> f32 {
    a + (b - a) * ((v - from) / (to - from)).clamp(0.0, 1.0)
}

/// The points looked at in the 128 pixels around the sun.
pub fn points(sun: [f32; 2]) -> [[f32; 2]; 64] {
    std::array::from_fn(|i| [sun[0] - 56.0 + (i % 8) as f32 * 16.0, sun[1] - 56.0 + (i / 8) as f32 * 16.0])
}

/// How much a background's sprite hides what lies behind it at a point, 0 to 1.
pub fn hides(s: &Sprite, p: [f32; 2], content: &Content) -> f32 {
    let at = [(p[0] - s.dst[0]) / s.dst[2], (p[1] - s.dst[1]) / s.dst[3]];
    if s.color[3] <= 0.0 || s.rot != 0.0 || s.origin != [0.0; 2] || !at.iter().all(|v| (0.0..1.0).contains(v)) {
        return 0.0;
    }
    let at = [if s.flip_x { 1.0 - at[0] } else { at[0] }, if s.flip_y { 1.0 - at[1] } else { at[1] }];
    (s.color[3] * content.solidity(s.texture, s.src[0] + at[0] * s.src[2], s.src[1] + at[1] * s.src[3])).min(1.0)
}

/// [`hides`] of a cloud: its corners are where the view has them, the slight turn it may have is left out.
pub fn cloud_hides(m: &BgMisc, p: [f32; 2], content: &Content) -> f32 {
    let MiscS0::Texture(texture) = m.s0 else { return 0.0 };
    let (Some(a), Some(b)) = (m.vertices.first(), m.vertices.last()) else { return 0.0 };
    let at = [0, 1].map(|i| (p[i] - a.position[i]) / (b.position[i] - a.position[i]));
    if !at.iter().all(|v| (0.0..1.0).contains(v)) {
        return 0.0;
    }
    let uv = [0, 1].map(|i| a.uv[i] + at[i] * (b.uv[i] - a.uv[i]));
    // The pass's image size: the sheet's own.
    let Some((w, h)) = content.size_of_solid(texture) else { return 0.0 };
    f32::from(a.color[3]) / 255.0 * content.solidity(texture, uv[0] * w, uv[1] * h)
}

/// What the hills and then the clouds leave free of each point around the sun ([`points`]), 0 to 1. Of the thousands of pieces of a cave only
/// those that reach the points are asked, and none once nothing is left.
pub fn free(sun: [f32; 2], hills: &[Sprite], clouds: &[BgMisc], content: &Content) -> [f32; 64] {
    let points = points(sun);
    let near: Vec<&Sprite> = hills.iter().filter(|s| touches(s, points[0], points[63])).collect();
    points.map(|p| {
        let mut free = 1.0;
        for a in near.iter().map(|s| hides(s, p, content)).chain(clouds.iter().map(|m| cloud_hides(m, p, content))) {
            free *= 1.0 - a;
            if free == 0.0 {
                break;
            }
        }
        free
    })
}

/// Whether a sprite that is not turned reaches the rectangle between two corners.
pub fn touches(s: &Sprite, first: [f32; 2], last: [f32; 2]) -> bool {
    (0..2).all(|i| s.dst[i] <= last[i] && s.dst[i] + s.dst[i + 2] >= first[i])
}

/// How much of the 128 pixels around the sun is sky, 0 to 1: `at` is where it is in the world, `free` what the hills and clouds leave of
/// each point ([`points`]).
pub fn visibility(w: &World, at: [f32; 2], free: &[f32; 64]) -> f32 {
    let open = |p: [f32; 2]| {
        let (x, y) = ((p[0] / 16.0).floor() as i32, (p[1] / 16.0).floor() as i32);
        if !w.in_bounds(x, y) {
            return true;
        }
        let t = w.tile(x, y);
        let solid = t.nactive() && trs_world::tables::main::TILE_SOLID.has(t.tile_type as u32) && !trs_world::tables::main::TILE_SOLID_TOP.has(t.tile_type as u32);
        t.wall == 0 && !solid
    };
    points(at).into_iter().zip(free).filter(|(p, _)| open(*p)).map(|(_, f)| f).sum::<f32>() / 64.0
}

/// The light behind the leaves of a frame.
#[derive(Clone, Copy, Debug)]
pub struct Leaves {
    /// Where the sun is, in the unscaled view, and the view's size.
    sun: [f32; 2],
    view: [f32; 2],
    strength: f32,
    color: [f32; 3],
}

/// `DrawAfterAllObjects`'s strength, before what hides the sun; `x` is the sun's place across the view (0 to 1).
fn leaf_strength(sky: &SkyInputs, x: f32) -> f32 {
    if !sky.day_time || sky.eclipse {
        return 0.0;
    }
    let t = sky.time as f32;
    let rise = remap(t, 1200.0, 5400.0, 0.0, 1.0) * remap(t, 1200.0, 7200.0, 1.0, 0.0) * 0.3;
    let set = remap(t, 43200.0, 49800.0, 0.0, 1.0) * remap(t, 52200.0, 53400.0, 1.0, 0.0) * 0.4;
    rise.max(set * set) * 0.4 * remap(x.min(1.0 - x), 0.0, 1.0 / 96.0, 0.0, 1.0)
}

impl Leaves {
    /// `None` when the leaves are drawn plain.
    pub fn new(sky: &SkyInputs, sun: [f32; 2], view: [f32; 2], seen: f32) -> Option<Self> {
        let strength = leaf_strength(sky, sun[0] / view[0]) * seen;
        if strength <= 0.0 {
            return None;
        }
        let [h, s, l] = trs_ui::slot::rgb_to_hsl(SUN);
        let c = hsl_to_rgb(h, (s * 8.0).clamp(0.0, 1.0), l);
        let mix = |c: u8, to: f32| (c as f32 * 0.5 * 0.2 + to * 0.8) / 255.0;
        Some(Self { sun, view, strength, color: [mix(c[0], 255.0), mix(c[1], 200.0), mix(c[2], 0.0)] })
    }

    /// The piece `t` with the `LitNature` pass. `seams`: [`TreeDraw::lit`]; `had`: how many are lit already.
    #[allow(clippy::too_many_arguments)]
    pub fn lit(&self, t: &TreeDraw, texture: TextureId, seams: i8, cam: [f32; 2], zoom: f32, after_sprites: usize, size: Option<(u32, u32)>, had: usize) -> Option<BgMisc> {
        if had >= PIECES {
            return None;
        }
        let (tw, th) = size?;
        let pass = trs_present::misc_draw::misc_pass_index("LitNature")?;
        let at = [t.pos[0] - cam[0], t.pos[1] - cam[1]];
        let [sx, sy, sw, sh] = t.src.map(|v| v as f32);
        let params = MiscParams {
            color: self.color,
            shader_specific_data: [self.sun[0], self.sun[1], self.strength, seams as f32],
            source_rect: [sx, sy, sw, sh],
            draw_position: at,
            image_size0: [tw as f32, th as f32],
            image_size1: [1.0; 2],
            ..Default::default()
        };
        let registers = trs_present::misc_draw::misc_registers(pass, &params).ok()?;
        let (sin, cos) = t.rotation.sin_cos();
        let vertices = [(0.0, 0.0), (sw, 0.0), (0.0, sh), (sw, sh)]
            .map(|(cx, cy): (f32, f32)| {
                let (x, y) = ((cx - t.origin[0]) * t.scale, (cy - t.origin[1]) * t.scale);
                let u = if t.flip { sw - cx } else { cx };
                MiscVertex { position: [at[0] + cos * x - sin * y, at[1] + sin * x + cos * y, 0.0], color: t.color, uv: [(sx + u) / tw as f32, (sy + cy) / th as f32, 0.0] }
            })
            .to_vec();
        Some(BgMisc {
            pass: ShaderId::misc(pass as u16),
            vertices,
            indices: [0, 1, 2, 2, 1, 3],
            registers,
            matrix: trs_present::misc_draw::matrix_columns(trs_present::strip_drawers::normalized_view_matrix(self.view[0], self.view[1], zoom)),
            s0: MiscS0::Texture(texture),
            after_sprites,
        })
    }
}

const SHEETS: [&str; 4] = ["Images/Misc/Sunflare/Lens/PointBlurry", "Images/Misc/Sunflare/Lens/PointSharp", "Images/Misc/Sunflare/Lens/Flare1", "Images/Misc/Sunflare/Lens/Flare2"];

/// `LensFlareElement`: the picture, how often, the distance from the sun and its step, the scale and its step, the colour and its strength of
/// 255, the step of the strength, the rotation.
type Element = (usize, i32, [f32; 2], [f32; 2], [u8; 3], f32, f32, f32);
const PI: f32 = std::f32::consts::PI;
const WHITE: [u8; 3] = [255; 3];
const SUNSET: [Element; 7] = [
    (0, 3, [0.33, 0.05], [0.3, -0.04], [43, 32, 0], 120.0, -0.125, 0.0),
    (1, 3, [0.03, 0.05], [0.3, 0.04], [43, 32, 0], 120.0, -0.125, 0.0),
    (0, 1, [0.41, 0.0], [0.3, 0.0], [255, 0, 65], 30.0, 0.0, 0.0),
    (2, 1, [0.475, 0.0], [0.3, 0.0], WHITE, 40.0, 0.0, 0.0),
    (2, 6, [0.225, 0.04], [0.24, -0.04], WHITE, 20.0, 0.0, 0.0),
    (0, 1, [0.6, 0.0], [1.0, 0.0], [255, 157, 0], 40.0, 0.0, 0.0),
    (3, 1, [0.65, 0.0], [0.4, 0.0], WHITE, 10.0, 0.0, PI),
];
const SUNRISE: [Element; 7] = [
    (1, 3, [0.33, 0.05], [0.3, -0.04], [0, 32, 43], 120.0, -0.125, 0.0),
    (1, 3, [0.03, 0.05], [0.3, 0.04], [0, 32, 43], 120.0, -0.125, 0.0),
    (0, 1, [0.41, 0.0], [0.3, 0.0], [65, 0, 255], 30.0, 0.0, 0.0),
    (2, 1, [0.525, 0.0], [0.3, 0.0], WHITE, 40.0, 0.0, 0.01),
    (2, 6, [0.225, 0.04], [0.24, -0.04], WHITE, 20.0, 0.0, 0.0),
    (0, 1, [0.6, 0.0], [1.0, 0.0], [0, 157, 255], 40.0, 0.0, 0.0),
    (3, 1, [0.65, 0.0], [0.38, 0.0], WHITE, 10.0, 0.0, PI),
];

/// `AdjustIntensity`; `scorch` is `Player.sunScorchCounter`.
fn intensity(seen: f32, celestial: f32, scorch: u16) -> f32 {
    if scorch > 0 {
        let k = 1.0 - (scorch as f32 / 300.0).clamp(0.0, 1.0);
        return (1.0 - k * k) * celestial * 5.0;
    }
    let v = seen * celestial;
    v * v * v
}

/// The flare on the lens, and how the player moved in the last four ticks.
#[derive(Default)]
pub struct Flare {
    tex: [Option<(TextureId, (u32, u32))>; 4],
    way: std::collections::VecDeque<[f32; 2]>,
}

impl Flare {
    /// A tick with the player at `at`.
    pub fn tick(&mut self, at: [f32; 2]) {
        self.way.push_front(at);
        self.way.truncate(4);
    }

    /// `seen`: how much of the sun is free. `camera_y` is `Main.screenPosition.Y`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, sky: &SkyInputs, sun: [f32; 2], view: [f32; 2], camera_y: f32, scorch: u16, seen: f32, zoom: f32, content: &mut Content, renderer: &dyn Renderer, out: &mut Vec<Sprite>) {
        let (sunset, sunrise, celestial) = trs_world::light::sky::horizon_visibilities3(sky);
        let parts = [(&SUNRISE, intensity(sunrise, celestial, scorch)), (&SUNSET, intensity(sunset, celestial, scorch))];
        if seen <= 0.0 || parts.iter().all(|p| p.1 <= 0.01) {
            return;
        }
        for (name, t) in SHEETS.iter().zip(&mut self.tex) {
            if t.is_none() {
                *t = content.texture(name, renderer).and_then(|id| Some((id, content.texture_dims(name)?)));
            }
        }
        let centre = [view[0] / 2.0, view[1] / 2.0];
        let moved = self.way.front().zip(self.way.back()).map_or([0.0; 2], |(a, b)| [a[0] - b[0], a[1] - b[1]]);
        let to_sun = [sun[0] - centre[0], sun[1] - centre[1]];
        let far = to_sun[0].hypot(to_sun[1]);
        let slide = if far > 0.0 { (moved[0] * to_sun[0] + moved[1] * to_sun[1]) / far } else { -moved[1] };
        let angle = (centre[1] - sun[1]).atan2(centre[0] - sun[0]);
        for (elements, power) in parts.into_iter().filter(|p| p.1 > 0.01) {
            for &(tex, times, distance, scale, color, strength, fade, turn) in elements {
                let Some((id, (w, h))) = self.tex[tex] else { continue };
                for i in (0..times).map(|i| i as f32) {
                    let k = strength / 255.0 * (1.0 + fade * i) * power;
                    let c = color.map(|v| (v as f32 * k).min(255.0) / 255.0 * seen);
                    let d = (distance[0] + distance[1] * i + slide * -0.0002) % 1.0 * 2.0;
                    let at = [0, 1].map(|a| (sun[a] + (centre[a] - sun[a]) * d) * zoom);
                    let s = (scale[0] + scale[1] * i) * zoom;
                    let (w, h) = (w as f32, h as f32);
                    let mut sprite = Sprite::plain(id, [0.0, 0.0, w, h], [at[0], at[1], w * s, h * s], [c[0], c[1], c[2], 0.0]);
                    sprite.origin = [w / 2.0, h / 2.0];
                    sprite.rot = angle + if turn == 0.0 { camera_y * 0.001 } else { turn };
                    out.push(sprite);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_hides_the_sun() {
        let mut w = World::new(100, 100);
        assert_eq!(visibility(&w, [800.0, 800.0], &[1.0; 64]), 1.0);
        for x in 0..100 {
            for y in 50..100 {
                w.tile_mut(x, y).set_active(true);
            }
        }
        assert_eq!(visibility(&w, [800.0, 800.0], &[1.0; 64]), 0.5);
        assert_eq!(visibility(&w, [800.0, 1200.0], &[1.0; 64]), 0.0);
        assert_eq!(visibility(&w, [-500.0, 800.0], &[1.0; 64]), 1.0);
    }

    /// The pieces left out change nothing of what every piece asked says.
    #[test]
    fn only_the_pieces_near_the_sun_count() {
        let content = Content::new();
        let sun = [400.0, 300.0];
        let piece = |k: usize| Sprite::solid((k % 50) as f32 * 16.0 + 3.0, (k / 50) as f32 * 16.0 - 5.0, 16.0, 16.0, [0.0, 0.0, 0.0, (k % 7) as f32 / 6.0]);
        for hills in [(0..2000).map(piece).collect::<Vec<_>>(), (0..2000).step_by(3).map(piece).collect(), vec![Sprite::solid(0.0, 0.0, 1920.0, 300.0, [0.0, 0.0, 0.0, 1.0])], vec![]] {
            let every = points(sun).map(|p| hills.iter().map(|s| hides(s, p, &content)).fold(1.0, |free, a| free * (1.0 - a)));
            assert_eq!(free(sun, &hills, &[], &content), every);
        }
    }

    #[test]
    fn leaves_are_lit_in_the_morning_and_the_evening() {
        let at = |time: f64, day_time: bool| leaf_strength(&SkyInputs { time, day_time, ..Default::default() }, 0.5);
        assert!(at(4000.0, true) > 0.0 && at(50000.0, true) > at(45000.0, true));
        assert_eq!((at(27000.0, true), at(4000.0, false)), (0.0, 0.0));
        assert_eq!(leaf_strength(&SkyInputs { time: 4000.0, day_time: true, ..Default::default() }, 0.0), 0.0);
    }

    #[test]
    fn the_flare_grows_with_the_cube() {
        assert_eq!(intensity(0.5, 1.0, 0), 0.125);
        assert_eq!(intensity(0.0, 1.0, 300), 5.0);
    }
}
