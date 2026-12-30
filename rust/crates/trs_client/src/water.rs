//! The waves on water (plan 80, V-7): `WaterShaderData`, and `Main.CalculateWaterStyle`.
//!
//! Vanilla keeps the waves in a picture of a quarter of the screen's size (red: height, green: speed) and steps it once a tick with the pass
//! `WaterProcessor`; what moves in water is drawn into it with `WaterDistortionObject`, ripples as they are. The filter `FilterWaterDistortion`
//! reads it, and `Main.waterTarget` for where water is. Here both pictures are made on the CPU, in bytes as vanilla's targets hold them (the
//! rounding ends small waves), and only while water is in view. At the default `WaveQuality` 2 projectiles make no waves and honey and lava
//! are not thicker than water.

use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

use terraria_rs::sim::snapshot::{Snapshot, SNAP_NPC, SNAP_PLAYER, SNAP_PROJECTILE, SNAP_STATUS_WET};
use trs_assets::AssetRoot;
use trs_render::MiscImageId;
use trs_world::draw::Tex;
use trs_world::scene_metrics::SceneMetrics;

use crate::map_heads::HeadSheets;
use crate::world_view::WorldView;

/// `Main.CalculateWaterStyle()`.
pub fn water_style(m: &SceneMetrics, bg_style: i32, remix: bool, blood_moon: bool, rock_layer: f64) -> i32 {
    if m.active_fountain_color >= 0 {
        return m.active_fountain_color;
    }
    if blood_moon {
        return 9;
    }
    let y = m.tile_center.y as f64;
    match bg_style {
        1 | 5 => 2,
        3 => 3,
        8 | 14 => 10,
        6 | 13 => 4,
        7 => 5,
        2 if !remix && m.below_surface => 12,
        2 => 6,
        4 => 13,
        _ if remix && y > rock_layer => 7,
        _ if remix && m.below_surface => 8,
        _ if remix => 0,
        _ if y > rock_layer + 40.0 => if m.zone_glowshroom { 7 } else { 8 },
        _ if m.below_surface => 7,
        _ => 0,
    }
}

/// What the filter binds: an image, its size in its own unit, and the world pixel of its first corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Images {
    pub waves: (MiscImageId, [f32; 2], [f32; 2]),
    pub water: (MiscImageId, [f32; 2], [f32; 2]),
}

/// `new Color(0.5f, 0.5f, 0f, 1f)`.
const FLAT: [u8; 4] = [127, 127, 0, 255];

/// `Ripple`: where in the world, the colour, the size, the turn, and the part of `Images/Misc/Ripples`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ripple {
    at: [f32; 2],
    color: [u8; 4],
    size: [f32; 2],
    turn: f32,
    round: bool,
}

/// `new Color(0.5f, g, 0f, 1f) * k`.
fn wave_data(g: f32, k: f32) -> [u8; 4] {
    [0.5, g, 0.0, 1.0].map(|v: f32| (((v * 255.0).clamp(0.0, 255.0) as u8) as f32 * k).clamp(0.0, 255.0) as u8)
}

/// Something that moves in water.
#[derive(Clone, Copy, Debug, Default)]
struct Swimmer {
    wet: bool,
    /// `wetCount`: runs after it entered or left.
    count: u8,
    velocity: [f32; 2],
    seen: u64,
}

pub struct Waves {
    size: [usize; 2],
    /// The quarter pixel of the first corner.
    origin: [i32; 2],
    buffer: Vec<[u8; 4]>,
    next: Vec<[u8; 4]>,
    /// The waves are kept from the last frame.
    kept: bool,
    queued: u32,
    ripples: Vec<Ripple>,
    swimmers: HashMap<(i32, i32), (Swimmer, Option<Swimmer>)>,
    ticks: u64,
    water: Vec<u8>,
    sheets: HeadSheets,
    solid: HashMap<Tex, Option<(usize, Vec<u8>)>>,
}

fn len(v: [f32; 2]) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

impl Waves {
    pub fn new(root: Option<Arc<AssetRoot>>) -> Self {
        Self { size: [0; 2], origin: [0; 2], buffer: Vec::new(), next: Vec::new(), kept: false, queued: 0, ripples: Vec::new(), swimmers: HashMap::new(), ticks: 0, water: Vec::new(), sheets: HeadSheets::from_root(root), solid: HashMap::new() }
    }

    /// One tick of the game: who went into water or out of it, and the Last Prism's beams (Projectile.cs 32319-32325).
    pub fn tick(&mut self, snap: &Snapshot) {
        self.ticks += 1;
        self.queued += 1;
        for r in &snap.entities {
            if r.kind == SNAP_PROJECTILE && r.type_ == 632 && r.scale > 0.15 {
                let k = 0.1 * (snap.world.global_time_wrapped_hourly * 20.0).sin();
                let speed = [r.velocity_x, r.velocity_y];
                let (size, turn) = ([len(speed) * r.local_ai[1], r.width as f32 * r.scale], speed[1].atan2(speed[0]));
                let at = [r.x + size[0] * 0.5 * turn.cos(), r.y + size[0] * 0.5 * turn.sin()];
                self.queue(Ripple { at, color: wave_data(0.1 * k.signum() + 0.5, k.abs()), size, turn, round: false });
            }
            if r.kind != SNAP_NPC && r.kind != SNAP_PLAYER {
                continue;
            }
            let wet = r.status & SNAP_STATUS_WET != 0;
            let s = self.swimmers.entry((r.kind as i32, r.index)).or_insert((Swimmer { wet, ..Swimmer::default() }, None));
            s.1 = (s.0.seen + 1 == self.ticks).then_some(s.0);
            let mut count = s.0.count;
            if s.0.wet != wet && count == 0 {
                count = 10;
            }
            s.0 = Swimmer { wet, count: count.saturating_sub(1), velocity: [r.velocity_x, r.velocity_y], seen: self.ticks };
        }
        let now = self.ticks;
        self.swimmers.retain(|_, s| s.0.seen == now);
    }

    fn queue(&mut self, r: Ripple) {
        if self.ripples.len() < 200 {
            self.ripples.push(r);
        }
    }

    /// `QueueRipple(position)`: a drop fell into water.
    pub fn drop_at(&mut self, at: [f32; 2]) {
        self.queue(Ripple { at, color: wave_data(1.0, 1.0), size: [4.0; 2], turn: 0.0, round: false });
    }

    /// The pictures of this frame, after [`WorldView::draw`]; `set` hands one to the renderer (its number, size, bytes a pixel, contents).
    pub fn frame(&mut self, v: &WorldView, px: (u32, u32), snap: Option<&Snapshot>, set: &mut dyn FnMut(usize, (u32, u32), usize, &[u8]) -> Option<MiscImageId>) -> Option<Images> {
        let steps = std::mem::take(&mut self.queued).min(2);
        if v.water_cells.is_empty() || px.0 == 0 || px.1 == 0 {
            self.kept = false;
            self.ripples.clear();
            return None;
        }
        let tl = v.top_left(px);
        // A border of one keeps what the filter reads beyond the edge flat.
        let size = [px.0 as usize / 4 + 4, px.1 as usize / 4 + 4];
        if self.size != size || !self.kept {
            self.size = size;
            self.buffer = vec![FLAT; size[0] * size[1]];
            self.next = self.buffer.clone();
            self.origin = tl.map(|v| (v / 4.0).floor() as i32 - 1);
            self.kept = true;
        }
        for _ in 0..steps {
            if let Some(snap) = snap {
                self.draw_swimmers(v, snap);
            }
            self.draw_ripples();
            let origin = tl.map(|v| (v / 4.0).floor() as i32 - 1);
            self.step([origin[0] - self.origin[0], origin[1] - self.origin[1]], Some(&v.pool));
            self.origin = origin;
        }
        let waves = set(0, (size[0] as u32, size[1] as u32), 4, self.buffer.as_flattened())?;
        let corner = tl.map(f32::floor);
        self.draw_water(v, px, corner);
        let water = set(1, px, 1, &self.water)?;
        Some(Images { waves: (waves, size.map(|v| v as f32), self.origin.map(|v| v as f32 * 4.0)), water: (water, [px.0 as f32, px.1 as f32], corner) })
    }

    /// `DrawWaves`, the NPCs and the players.
    fn draw_swimmers(&mut self, v: &WorldView, snap: &Snapshot) {
        for r in &snap.entities {
            let Some(&(s, before)) = self.swimmers.get(&(r.kind as i32, r.index)) else { continue };
            if (r.kind != SNAP_NPC && r.kind != SNAP_PLAYER) || (!s.wet && s.count == 0) {
                continue;
            }
            let (w, h) = (r.width as f32, r.height as f32);
            let centre = [r.x + w / 2.0, r.y + h / 2.0];
            let speed = len(s.velocity);
            let way = if speed > 0.0 { [s.velocity[0] / speed, s.velocity[1] / speed] } else { [0.0; 2] };
            let (tx, ty) = ((centre[0] / 16.0) as i32, (centre[1] / 16.0) as i32);
            let thick = if v.world.in_bounds(tx, ty) && v.world.tile(tx, ty).liquid > 0 && matches!(v.world.tile(tx, ty).liquid_type(), 1 | 2) { 0.3 } else { 1.0 };
            let at = [centre[0] - way[0] * 10.0, centre[1] - way[1] * 10.0];
            let (color, dir, turn, ripple) = if r.kind == SNAP_NPC {
                let (sin, cos) = (-r.rotation).sin_cos();
                let local = [(s.velocity[0] * cos - s.velocity[1] * sin) / h, (s.velocity[0] * sin + s.velocity[1] * cos) / w];
                let long = len(local);
                let k = long * long;
                let was = before.map_or(s.velocity, |b| b.velocity);
                let k = (k * 0.3 + 0.7 * k * (1024.0 / (h * w))).min(0.08) + len([s.velocity[0] - was[0], s.velocity[1] - was[1]]) * 0.5;
                (k * thick, [local[0] / long, local[1] / long], r.rotation, 0.195 * speed.sqrt())
            } else {
                let k = 0.05 * speed.sqrt() * thick;
                (k, way, 0.0, k * 3.0)
            };
            if s.wet && speed > 0.0 {
                self.object(at, [w * 2.0, h * 2.0], turn, dir, 0.5 * color);
            }
            if s.count != 0 && speed > 0.0 {
                let ahead = if s.wet { 5.0 } else { -20.0 };
                let signed = if s.wet { ripple } else { -ripple };
                let k = (ripple * 10.0).clamp(0.0, 1.0);
                let data = wave_data(signed * 0.5 + 0.5, if r.kind == SNAP_NPC { 0.5 } else { ripple.min(1.0) });
                self.queue(Ripple { at: [centre[0] + way[0] * ahead, centre[1] + way[1] * ahead], color: data, size: [w * k, h * (s.count as f32 / 9.0) * k], turn: 0.0, round: true });
            }
        }
    }

    /// Draws a turned rectangle around `at` (world pixels) over the waves; `pixel` gives the colour at 0 to 1 across and down it.
    fn quad(&mut self, at: [f32; 2], size: [f32; 2], turn: f32, pixel: impl Fn([f32; 2]) -> [u8; 4]) {
        let at = [at[0] / 4.0 - self.origin[0] as f32, at[1] / 4.0 - self.origin[1] as f32];
        let size = size.map(|v| v / 4.0);
        if !(size[0] > 0.0 && size[1] > 0.0 && at[0].is_finite() && at[1].is_finite()) {
            return;
        }
        let (sin, cos) = turn.sin_cos();
        let reach = [(size[0] * cos.abs() + size[1] * sin.abs()) / 2.0, (size[0] * sin.abs() + size[1] * cos.abs()) / 2.0];
        let range = |k: usize| (at[k] - reach[k]).floor().max(0.0) as usize..((at[k] + reach[k]).ceil().max(0.0) as usize).min(self.size[k]);
        let (xs, ys) = (range(0), range(1));
        for y in ys {
            for x in xs.clone() {
                let d = [x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]];
                let t = [(d[0] * cos + d[1] * sin) / size[0] + 0.5, (d[1] * cos - d[0] * sin) / size[1] + 0.5];
                if t.iter().any(|v| !(0.0..1.0).contains(v)) {
                    continue;
                }
                let c = pixel(t);
                let left = 255 - c[3] as u32;
                let p = &mut self.buffer[y * self.size[0] + x];
                *p = std::array::from_fn(|i| (c[i] as u32 + (p[i] as u32 * left + 127) / 255).min(255) as u8);
            }
        }
    }

    /// The pass `WaterDistortionObject`: a crest before what moves.
    fn object(&mut self, at: [f32; 2], size: [f32; 2], turn: f32, dir: [f32; 2], strength: f32) {
        let byte = |v: f32| (v * 255.0).clamp(0.0, 255.0) as u8 as f32 / 255.0;
        let (dir, strength) = (dir.map(|v| byte(v * 0.5 + 0.5) - 0.5), byte(strength));
        let long = len(dir);
        if strength == 0.0 || !(long > 0.0) {
            return;
        }
        self.quad(at, size, turn, |t| {
            let p = [t[0] - 0.5, t[1] - 0.5];
            let far = len(p).max(1e-6);
            let ahead = (-(dir[0] * p[0] + dir[1] * p[1]) / (long * far) - 0.2).max(0.0);
            let angle = (far * 25.12).max(6.28);
            let wave = if angle >= 12.56 { 0.0 } else { (-angle.cos()).max(0.0) };
            let k = (ahead * wave * strength).clamp(0.0, 1.0);
            let k = (k * 255.0).round() as u8;
            [k, 0, 0, k]
        });
    }

    fn draw_ripples(&mut self) {
        if self.ripples.is_empty() {
            return;
        }
        let Some(sheet) = self.sheets.get("Images/Misc/Ripples") else { return };
        for r in std::mem::take(&mut self.ripples) {
            let top = if r.round { 65 } else { 1 };
            self.quad(r.at, r.size, r.turn, |t| {
                let c = sheet.texel(1 + (t[0] * 62.0) as i32, top + (t[1] * 62.0) as i32);
                std::array::from_fn(|i| ((c[i] as u32 * r.color[i] as u32 + 127) / 255) as u8)
            });
        }
    }

    /// The pass `WaterProcessor`, on the picture moved by `by`; its rows are shared out to the threads of `pool`.
    fn step(&mut self, by: [i32; 2], pool: Option<&rayon::ThreadPool>) {
        let [w, h] = self.size;
        // What is left of a wave after a step.
        let damp = (-0.0551415533f32).exp2();
        let height: [f32; 256] = std::array::from_fn(|i| i as f32 / 255.0 * 2.0 - 1.0);
        let speed: [f32; 256] = std::array::from_fn(|i| {
            let v = i as f32 / 255.0 * 3.33333325 - 1.66666663;
            v * v.abs()
        });
        let old = &self.buffer;
        let line = |(y, row): (usize, &mut [[u8; 4]])| {
            let from = y as i32 + by[1];
            if from < 0 || from >= h as i32 {
                row.fill(FLAT);
                return;
            }
            let from = from as usize;
            let line = |y: usize| &old[y * w..(y + 1) * w];
            let (up, here, down) = (line(from.saturating_sub(1)), line(from), line((from + 1).min(h - 1)));
            for (x, out) in row.iter_mut().enumerate() {
                let at = x as i32 + by[0];
                if at < 0 || at >= w as i32 {
                    *out = FLAT;
                    continue;
                }
                let at = at as usize;
                let around = height[here[at.saturating_sub(1)][0] as usize] + height[here[(at + 1).min(w - 1)][0] as usize] + height[up[at][0] as usize] + height[down[at][0] as usize];
                let was = height[here[at][0] as usize];
                let now = ((around * 0.25 - was) * 2.0 + speed[here[at][1] as usize] + was) * damp;
                let moved = now - was;
                let x = ((now * 0.5 + 0.5) * 512.0 + 0.5).floor() / 512.0;
                let y = moved.abs().sqrt().copysign(moved) * 0.3 + 0.5;
                *out = [(x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8, (y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8, 0, 255];
            }
        };
        match pool {
            Some(pool) => pool.install(|| self.next.par_chunks_mut(w).with_min_len(16).enumerate().for_each(line)),
            None => self.next.chunks_mut(w).enumerate().for_each(line),
        }
        std::mem::swap(&mut self.buffer, &mut self.next);
    }

    /// `Main.waterTarget`, as far as the filter reads it: whether a pixel has liquid.
    fn draw_water(&mut self, v: &WorldView, px: (u32, u32), corner: [f32; 2]) {
        let (w, h) = (px.0 as i32, px.1 as i32);
        self.water.clear();
        self.water.resize((w * h) as usize, 0);
        for c in &v.water_cells {
            if c.color[3] < 3 {
                continue;
            }
            let sheets = &self.sheets;
            let sheet = self.solid.entry(c.tex).or_insert_with(|| {
                let t = sheets.get(&c.tex.key())?;
                Some((t.width as usize, t.rgba.chunks_exact(4).map(|p| if p[3] > 4 { 255 } else { 0 }).collect()))
            });
            let Some((wide, solid)) = sheet else { continue };
            let [sx, sy, sw, sh] = c.src;
            let (x, y) = ((c.pos[0] - corner[0]) as i32, (c.pos[1] - corner[1]) as i32);
            let (from, to) = ((-x).max(0), sw.min(w - x).min(*wide as i32 - sx));
            if from >= to {
                continue;
            }
            for k in (-y).max(0)..sh.min(h - y) {
                let source = ((sy + k) as usize * *wide) + (sx + from) as usize;
                let Some(line) = solid.get(source..source + (to - from) as usize) else { break };
                let at = ((y + k) * w + x + from) as usize;
                self.water[at..at + line.len()].iter_mut().zip(line).for_each(|(a, b)| *a |= b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waves() -> Waves {
        let mut w = Waves::new(None);
        w.size = [64, 48];
        w.buffer = vec![FLAT; 64 * 48];
        w.next = w.buffer.clone();
        w
    }

    /// Still water stays still, and what moves right in it raises the picture before it, which then runs out and calms down.
    #[test]
    fn a_push_makes_a_wave_that_dies() {
        let mut w = waves();
        w.step([0, 0], None);
        assert!(w.buffer.iter().all(|p| p[0].abs_diff(127) <= 1));
        w.object([128.0, 96.0], [80.0, 80.0], 0.0, [1.0, 0.0], 0.5);
        let most = |w: &Waves| w.buffer.iter().map(|p| p[0].abs_diff(127)).max().unwrap();
        let first = most(&w);
        assert!(first > 20, "{first}");
        let far = |w: &Waves| w.buffer[24 * 64 + 8][0].abs_diff(127);
        assert!(far(&w) == 0);
        let mut reached = 0;
        for _ in 0..400 {
            w.step([0, 0], None);
            reached = reached.max(far(&w));
        }
        assert!(reached > 1 && most(&w) <= 3, "{reached} {}", most(&w));
    }

    /// The threads give what one gives.
    #[test]
    fn the_threads_change_nothing() {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let (mut one, mut many) = (waves(), waves());
        for w in [&mut one, &mut many] {
            w.object([128.0, 96.0], [80.0, 80.0], 0.4, [1.0, 0.3], 0.8);
        }
        for by in [[0, 0], [5, 3], [-2, -7], [0, 1], [100, 0], [0, 0]] {
            one.step(by, None);
            many.step(by, Some(&pool));
            assert!(one.buffer == many.buffer, "{by:?}");
        }
    }

    /// The picture follows the camera: a wave stays at its place in the world.
    #[test]
    fn the_waves_move_with_the_view() {
        let mut w = waves();
        w.buffer[20 * 64 + 30] = [255, 127, 0, 255];
        let mut still = waves();
        still.buffer.clone_from(&w.buffer);
        w.step([5, 3], None);
        still.step([0, 0], None);
        assert_eq!(w.buffer[17 * 64 + 25], still.buffer[20 * 64 + 30]);
    }
}
