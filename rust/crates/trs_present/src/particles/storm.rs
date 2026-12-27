//! The lightning of a storm and of the arc surge: `StormLightningParticle.cs`, `LightningGenerator.cs`, `StormLightningDrawer.cs` and
//! `LCG32Random.cs`.

use super::*;
use crate::strip_drawers::{StripDraw, Uniforms};
use crate::vertex_strip::{wrap_angle, VertexStrip};

struct Lcg(u32);
impl Lcg {
    fn double(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(-1_856_014_347i32 as u32).wrapping_add(1);
        f64::from(self.0) / 4_294_967_296.0
    }
    fn next(&mut self, max: i32) -> i32 {
        self.double();
        ((u64::from(self.0) * max as u64) >> 32) as i32
    }
}

type Range = (f32, f32);
fn along(r: Range, t: f32) -> f32 {
    r.0 + (r.1 - r.0) * t
}

#[derive(Clone, Debug)]
struct Bolt {
    at: Vec<Vec2>,
    turns: Vec<f32>,
    range: Range,
    depth: i32,
}

/// `LightningGenerator`.
#[derive(Clone, Copy, Debug)]
pub struct Generator {
    source_turn: f32,
    length: f32,
    turn: f32,
    step: f32,
    layers: usize,
    layer_factor: f32,
    across: f32,
    calm_after: f32,
    fork_threshold: f32,
    fork_reflect: f32,
    fork_length: f32,
    forks: i32,
    fork_depth: i32,
    fork_range: Range,
    collides: bool,
}

pub const STORM: Generator = Generator {
    source_turn: PI / 9.0,
    length: 1000.0,
    turn: 0.9,
    step: 8.0,
    layers: 4,
    layer_factor: 1.5,
    across: 5.0,
    calm_after: 0.8,
    fork_threshold: 0.65,
    fork_reflect: 0.4,
    fork_length: 0.8,
    forks: 2,
    fork_depth: 2,
    fork_range: (0.3, 0.8),
    collides: true,
};
pub const STRIKE: Generator = Generator { source_turn: PI / 36.0, length: 750.0, collides: false, ..STORM };

/// `GetArcSurgeWeaponGenerator`.
pub fn arc_surge(far: f32) -> Generator {
    let by = |a: f32, b: f32| remap(far, 0.0, 1000.0, a, b);
    Generator {
        source_turn: 0.0,
        length: 1.0,
        turn: 0.7,
        step: 6.0,
        layers: 5,
        layer_factor: 1.2,
        across: by(5.0, 1.0),
        calm_after: 0.7,
        fork_threshold: by(0.3, 0.5),
        fork_reflect: by(0.6, 0.2),
        fork_length: 0.7,
        forks: 3,
        fork_depth: 3,
        fork_range: (by(0.1, 0.5), 0.8),
        collides: true,
    }
}

fn dot(a: Vec2, b: Vec2) -> f32 {
    a.x * b.x + a.y * b.y
}

impl Generator {
    fn pick(&self, mut r: f64, chance: f32) -> Option<usize> {
        (0..self.layers).find(|_| {
            let hit = r >= f64::from(1.0 - chance);
            r /= f64::from(chance);
            hit
        })
    }

    /// `TileCollision`.
    fn hits(at: Vec2, w: &impl World) -> bool {
        let (x, y) = to_tile(at);
        if x < 0 || y < 0 || x >= w.max_tiles_x() || y >= w.max_tiles_y() {
            return false;
        }
        w.tile(x, y).is_some_and(|t| (t.active && t.solid && !t.solid_top && !t.in_active) || (t.liquid > 0 && at.y as i32 % 16 > 16 * (255 - i32::from(t.liquid)) / 255))
    }

    fn generate(&self, seed: u32, target: Vec2, direction: Vec2, w: &impl World) -> Vec<Bolt> {
        let by = (Lcg(seed).double() * 2.0 - 1.0) * f64::from(self.source_turn);
        let direction = rotated(direction, by) * self.length;
        let mut all = Vec::new();
        self.bolt(&mut all, seed, 0, target - direction, target, self.turn, self.step, (0.0, 1.0), w);
        all.iter_mut().for_each(|b| b.turns = turns(&b.at));
        all
    }

    #[allow(clippy::too_many_arguments)]
    fn bolt(&self, all: &mut Vec<Bolt>, seed: u32, depth: i32, start: Vec2, target: Vec2, strength: f32, step: f32, mut range: Range, w: &impl World) {
        let mut rng = Lcg(seed);
        let whole = range;
        let mut angle = 0f32;
        let mut layers = vec![0f32; self.layers];
        let end_tile = to_tile(target);
        let far = (target - start).length();
        let ahead = (target - start) / far;
        let side = Vec2::new(ahead.y, -ahead.x);
        let most = ((far * 2.0 / step).max(1.0)) as usize;
        let (mut at, mut points, mut forks) = (start, Vec::new(), 0);
        for _ in 0..most {
            points.push(at);
            let mut to = target - at;
            let left = dot(to, ahead);
            if left < step {
                break;
            }
            let t = (1.0 - left / far).clamp(0.0, 1.0);
            if self.collides && to_tile(at) != end_tile && Self::hits(at, w) {
                range.1 = along(whole, t);
                break;
            }
            to /= to.length();
            let off = (-dot(to, side) / (t.min(1.0 - t) * self.across * 2.0).max(0.01)).clamp(-1.0, 1.0);
            if let Some(layer) = self.pick(rng.double(), 0.5) {
                let mut power = strength;
                (layer + 1..self.layers).for_each(|_| power /= self.layer_factor);
                let mut roll = rng.double() as f32 * 2.0 - 1.0;
                roll += (off - roll * off.abs()) / 2.0;
                let now = roll * power;
                let change = now - layers[layer];
                angle += change;
                layers[layer] = now;
                if layer == self.layers - 1 {
                    let roll = rng.double() as f32;
                    let chance = remap(forks as f32, 0.0, self.forks as f32, 1.0, 0.0);
                    let other = angle - change * (1.0 + self.fork_reflect);
                    if change.abs() >= strength * self.fork_threshold && self.fork_range.0 <= t && t <= self.fork_range.1 && depth < self.fork_depth && roll < chance && other.abs() < PI * 4.0 / 9.0 {
                        forks += 1;
                        let reach = (1.0 - t) * self.fork_length;
                        let end = at + rotated(to, f64::from(other)) * far * reach;
                        self.bolt(all, rng.0.wrapping_add(1), depth + 1, at, end, strength * 0.9, step * 0.8, (along(whole, t), along(whole, t + reach)), w);
                    }
                }
            }
            let calm = remap(t, self.calm_after, 1.0, 0.0, 1.0) + remap(off.abs(), 0.5, 1.0, 0.0, 1.0);
            if let Some(layer) = self.pick(rng.double(), calm) {
                let layer = self.layers - 1 - layer;
                angle -= layers[layer];
                layers[layer] = 0.0;
            }
            at += rotated(to, f64::from(angle)) * step;
        }
        if depth == 0 || points.len() > 3 {
            all.push(Bolt { at: points, turns: vec![], range, depth });
        }
    }
}

/// `CalcRotations`.
fn turns(at: &[Vec2]) -> Vec<f32> {
    let mut all = vec![0f32; at.len()];
    if at.len() < 2 {
        return all;
    }
    let last = at.len() - 1;
    let mut before = to_rot(at[0] - at[1]);
    all[0] = before;
    for i in 1..last {
        let now = to_rot(at[i] - at[i + 1]);
        all[i] = before + wrap_angle(now - before) / 2.0;
        before = now;
    }
    all[last] = before;
    // `SmoothRotations`.
    let mut before = all[0];
    for i in 1..last {
        let now = all[i];
        all[i] = now + (wrap_angle(before - now) + wrap_angle(all[i + 1] - now)) / 2.0;
        before = now;
    }
    all
}

/// `StormLightningDrawer.AnimParams`.
#[derive(Clone, Copy, Debug)]
pub struct Anim {
    fade: [f32; 5],
    wave: [f32; 3],
}
pub const DEFAULT_ANIM: Anim = Anim { fade: [0.5, 0.1, 0.25, 0.75, 0.0], wave: [0.5, 0.15, 0.75] };
pub const ARC_ANIM: Anim = Anim { fade: [0.5, 0.1, 0.4, 1.0, 0.3], wave: [0.3, 0.3, 0.5] };

#[derive(Clone, Debug)]
pub struct Storm {
    colour: Color,
    width: f32,
    intensity: f32,
    anchor: i32,
    steady: bool,
    anim: Anim,
    age: i32,
    live: i32,
    /// The forks, and last the bolt itself.
    bolts: Vec<Bolt>,
}

/// A strip of lightning, in pixels of the picture.
pub struct Strip {
    pub draw: StripDraw,
}

impl Storm {
    /// `Prepare`. `anchor`: the player whose hand it leaves, or -1.
    #[allow(clippy::too_many_arguments)]
    pub fn new<W: World>(cx: &mut Cx<W>, from: &Generator, seed: u32, target: Vec2, direction: Vec2, live: i32, colour: Color, width: f32, intensity: f32, anim: Anim, anchor: i32) -> Self {
        let bolts = from.generate(seed, target, direction, &*cx.w);
        let s = Self { colour, width, intensity, anchor, steady: anchor >= 0, anim, age: 0, live, bolts };
        s.spawn_dust(cx, seed);
        s
    }
    pub fn end(&self) -> Vec2 {
        self.bolts.last().and_then(|b| b.at.last()).copied().unwrap_or_default()
    }
    fn start(&self) -> Vec2 {
        self.bolts.last().and_then(|b| b.at.first()).copied().unwrap_or_default()
    }

    /// `EmitSpawnDust`.
    fn spawn_dust<W: World>(&self, cx: &mut Cx<W>, seed: u32) {
        let mut rng = Lcg(seed);
        let held = self.anchor >= 0;
        let far = (self.end() - self.start()).length();
        let (kind, fast, small, back, every) = if held { (278, 1.2, 0.7, 2.0, remap(far, 100.0, 500.0, 2.0, 5.0)) } else { (226, 1.0, 0.4, 6.0, 10.0) };
        let colour = if held { self.colour * 1.2 } else { self.colour };
        let Some(main) = self.bolts.last() else { return };
        let n = main.at.len() as i32;
        let every = (n as f32 / every).ceil() as i32;
        for i in 5..n - 5 {
            if rng.next(every) != 0 {
                continue;
            }
            let (at, way) = (main.at[i as usize], -to_vec(main.turns[i as usize]));
            let a = cx.dust_perfect(at, kind, None, 0, Color::TRANSPARENT, 1.0);
            cx.hack_frame(a, 278);
            let velocity = way * ((3.0 + rng.double() as f32 * 6.5) * fast);
            let scale = small + rng.double() as f32 * 0.5;
            let d = cx.d(a);
            (d.color, d.velocity, d.fade_in, d.scale, d.no_gravity) = (colour, velocity, 0.0, scale, true);
            if self.steady {
                (d.no_light, d.no_light_emittance) = (true, true);
            }
            d.position -= velocity * back;
            if held && rng.next(n) >= i {
                cx.d(a).custom_data = CustomData::Player(self.anchor as usize);
            }
            let b = cx.clone_dust(a);
            let d = cx.d(b);
            if held {
                (d.velocity, d.scale, d.color) = (velocity, scale * 0.66, Color::new(255, 255, 255, 0));
            } else {
                d.velocity *= 0.5;
                d.scale -= 0.3;
            }
        }
    }

    pub fn update<W: World>(&mut self, cx: &mut Cx<W>) -> bool {
        let t = self.age as f32 / self.live as f32;
        let c = self.colour;
        if self.steady {
            let on = remap(t, 0.0, 0.3, 0.0, 1.0) * remap(t, 0.7, 1.0, 1.0, 0.0);
            let rgb = [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0 * on);
            self.bolts.last().iter().flat_map(|b| b.at.iter().step_by(20)).for_each(|at| cx.light(*at, rgb));
        }
        if self.anchor < 0 {
            let at = self.start();
            if t < 0.3 {
                spawn::spawn(cx, 62, Settings { position: at, info: i32::from_le_bytes([c.r, c.g, c.b, c.a]), ..Settings::default() });
            }
            if t < 0.5 {
                self.source_dust(cx, at, remap(t, 0.0, 0.4, 1.0, 0.0));
            }
        }
        self.age += 1;
        self.age >= self.live
    }

    fn source_dust<W: World>(&self, cx: &mut Cx<W>, at: Vec2, left: f32) {
        let c = self.colour;
        let plain = Color::new(c.r, c.g, c.b, 0);
        let twin = |cx: &mut Cx<W>, i: usize| {
            let still = cx.next(3) != 0;
            let d = cx.d(i);
            (d.scale, d.fade_in, d.no_gravity, d.no_light, d.no_light_emittance) = (1.8, 0.0, still, true, true);
            let b = cx.clone_dust(i);
            (cx.d(b).color, cx.d(b).scale) = (Color::new(255, 255, 255, 0), 1.3);
        };
        let up = Vec2::new(0.0, -4.0);
        for _ in 0..3 {
            if cx.next(4) == 0 && cx.float() <= left * 0.13 {
                let i = cx.dust(at, 16, 16, 306, 0.0, 0.0, 0, plain, 1.0);
                let v = cx.rotated_random(up, 1.570_796_370_506_286_6);
                cx.d(i).velocity = v * (0.5 + 0.2 * cx.dir());
                twin(cx, i);
            }
        }
        for k in [-1.0f32, 1.0] {
            if cx.next(4) == 0 && cx.float() <= left * 0.2 {
                let i = cx.dust_perfect(at, 306, Some(rotated(up, f64::from(PI / 4.0 * k))), 0, Color::TRANSPARENT, 1.0);
                cx.d(i).color = plain;
                twin(cx, i);
            }
        }
        for _ in 0..2 {
            if cx.next(4) == 0 && cx.float() <= 0.2 {
                let i = cx.dust_perfect(at, 226, None, 0, Color::TRANSPARENT, 1.0);
                cx.hack_frame(i, 278);
                // `velocity` is set anew after its first changes: only their draws of the dice stay.
                cx.float();
                let scale = 0.4 + cx.float() * 0.5;
                let velocity = cx.circular(3.0, 2.0) + Vec2::new(0.0, -2.0);
                let d = cx.d(i);
                (d.color, d.custom_data, d.velocity, d.scale, d.fade_in) = (c, CustomData::Color(c), velocity, scale, 0.0);
                (d.no_light, d.no_light_emittance) = (true, true);
                d.position -= velocity * 3.0;
            }
        }
    }

    pub fn draw(&mut self, d: &Look, out: &mut Vec<Drawn>) {
        if self.anchor >= 0 {
            let (first, last) = (self.start(), self.end());
            let far = dot(first - last, first - last);
            let moved = d.who(self.anchor).hand - first;
            for b in &mut self.bolts {
                for at in &mut b.at {
                    let near = (1.0 - dot(*at - first, *at - first) / far).clamp(0.0, 1.0);
                    *at += moved * (near * near);
                }
                b.turns = turns(&b.at);
            }
        }
        let t = self.age as f32 / self.live as f32;
        let [first, start, mid, end, last] = self.anim.fade;
        let [length, wave_in, wave_out] = self.anim.wave;
        let wave = |p: f32, at: f32, from: f32, to: f32| remap(p, -length + (1.0 + length) * at, (1.0 + length) * at, to, from);
        let opacity = remap(t, start, mid, first, 1.0) * remap(t, mid, end, 1.0, last);
        for b in &self.bolts {
            let main = b.depth == 0;
            let power = if main { 1.0 } else { 0.5 * 0.8f64.powi(b.depth - 1) as f32 } * self.intensity;
            let colour = |p: f32| {
                let p = along(b.range, p);
                let on = wave(p, remap(t, 0.0, wave_in, 0.0, 1.0), 0.0, 1.0) * wave(p, remap(t, 1.0 - wave_out, 1.0, 0.0, 1.0), 1.0, 0.0);
                let c = self.colour * on;
                [c.r, c.g, c.b, c.a]
            };
            let width = |p: f32| {
                let p = along(b.range, p);
                let w = self.width * remap(p, 0.5, 1.0, 1.0, 0.5) * remap(t, 0.5, 1.0, 1.0, 0.5);
                w * if b.range.1 < 1.0 { remap(b.range.1 - p, 0.1, 0.0, 1.0, if main { 0.5 } else { 0.0 }) } else { 1.0 }
            };
            let at: Vec<[f32; 2]> = b.at.iter().map(|p| [p.x, p.y]).collect();
            let mut strip = VertexStrip::new();
            strip.prepare_strip(&at, &b.turns, &colour, &width, [-d.screen.x, -d.screen.y], None, false);
            if let Some((verts, indices)) = strip.trail() {
                let uni = Uniforms { col: [1.0; 3], sec: [1.0; 3], sat: power, op: opacity, ssd: [0.0; 4] };
                out.push(Drawn::Strip(Strip { draw: StripDraw { misc: "StormLightning", uni, verts: verts.to_vec(), indices: indices.to_vec() } }));
            }
        }
    }
}
