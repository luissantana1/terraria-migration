//! `GameContent.Events.MoonlordDeathDrama` (plan 80, V-2): the blasts and the pieces of a dying Moon Lord, and the white the screen fades to. The
//! game's code asks for them only where it draws, so the window derives them from the NPCs' `ai` (NPC.cs 41236-41916, 83732).

use terraria_rs::sim::snapshot::{Snapshot, SNAP_NPC};
use trs_present::dust::{DustWorld, Spawn, Vec2};
use trs_render::{Renderer, Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::content::Content;
use crate::effects::{zoomed, Effects};
use crate::native_world::NativeWorld;
use crate::world_view::WorldView;

const SEED: i32 = 1337;
const EXPLOSION: usize = 4;
/// The pieces with their origins, where they start from the core, and how fast (`ThrowPieces`), then the blast.
const SHEETS: [&str; 5] = ["Spine", "Shoulder", "Torso", "Head", "Explosion"];
const PIECES: [([f32; 2], [f32; 2], f32); 4] = [([64.0, 150.0], [0.0, 50.0], 6.0), ([40.0, 120.0], [50.0, -120.0], 10.0), ([192.0, 252.0], [0.0, 0.0], 8.0), ([138.0, 185.0], [0.0, -200.0], 12.0)];

#[derive(Clone, Copy, Debug)]
struct Piece {
    what: usize,
    at: [f32; 2],
    velocity: [f32; 2],
    rot: f32,
    turn: f32,
}

#[derive(Clone, Copy, Debug)]
struct Blast {
    at: [f32; 2],
    count: i32,
    speed: i32,
}

/// A ring of dust 229 around a blast: where, how many, the first angle, how fast, scale, fade in.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: [f32; 2],
    pub points: f32,
    pub first: f32,
    pub speed: f32,
    pub scale: f32,
    pub fade_in: f32,
}

pub struct Drama {
    pieces: Vec<Piece>,
    blasts: Vec<Blast>,
    white: f32,
    tex: [Option<(TextureId, (i32, i32))>; 5],
    rand: UnifiedRandom,
    /// The core as the last tick had it: where, and how far its death was.
    core: Option<([f32; 2], f32)>,
}

impl Default for Drama {
    fn default() -> Self {
        Self { pieces: vec![], blasts: vec![], white: 0.0, tex: [None; 5], rand: UnifiedRandom::new(SEED), core: None }
    }
}

fn turned_up(a: f32) -> [f32; 2] {
    [-(f64::from(a).sin() as f32), f64::from(a).cos() as f32]
}

/// `RequestLight`: how white this NPC wants the screen.
fn wanted(t: i32, ai: [f32; 4]) -> Option<f32> {
    let k = |from: f32, to: f32, v: f32| ((v - from) / (to - from)).clamp(0.0, 1.0);
    let v = match (t, ai[0] as i32) {
        (398, -2 | -1) if ai[1] < 60.0 => ai[1] / 30.0,
        (398, 2) if ai[1] < 60.0 => ai[1] / 60.0,
        (398, 2) if ai[1] >= 480.0 => (ai[1] - 480.0) / 120.0,
        (398, 3) if ai[1] < 60.0 => ai[1] / 40.0,
        (548, _) if ai[1] == 1.0 => k(480.0, 600.0, ai[0]),
        (548, _) if ai[1] == 2.0 => k(480.0, 570.0, ai[0]),
        _ => return None,
    };
    Some(v.min(1.0))
}

impl Drama {
    /// One tick of the game: `centre` is the player's (`SceneMetrics.Center`). Gives the dust rings of the new blasts.
    pub fn tick(&mut self, snap: &Snapshot, v: &WorldView, centre: [f32; 2]) -> Vec<Ring> {
        let (right, down) = ((v.world.width as f32) * 16.0 - 480.0, (v.world.height as f32) * 16.0 - 480.0);
        let gone = |at: [f32; 2]| at[1] > down || at[0] < 480.0 || at[0] >= right;
        for p in &mut self.pieces {
            p.velocity[1] += 0.3;
            p.rot += p.turn;
            p.turn *= 0.99;
            p.at = [p.at[0] + p.velocity[0], p.at[1] + p.velocity[1]];
        }
        self.pieces.retain(|p| !gone(p.at));
        self.blasts.iter_mut().for_each(|b| b.count += 1);
        self.blasts.retain(|b| !gone(b.at) && b.count < b.speed * 7);

        let (mut light, mut rings, mut core) = (0f32, Vec::new(), None);
        for r in snap.entities.iter().filter(|r| r.kind == SNAP_NPC && matches!(r.type_, 398 | 548)) {
            let (ai, at) = (r.ai, [r.x + r.width as f32 / 2.0, r.y + r.height as f32 / 2.0]);
            if let Some(w) = wanted(r.type_, ai) {
                if (at[0] - centre[0]).hypot(at[1] - centre[1]) < 2000.0 {
                    light = light.max(w);
                }
            }
            if r.type_ != 398 || ai[0] != 2.0 {
                continue;
            }
            core = Some((at, ai[1]));
            if ai[1] % 3.0 == 0.0 && ai[1] < 580.0 && ai[1] > 60.0 {
                rings.extend(self.blast(v, at));
            }
        }
        // It ends in the tick its death reaches 600: the NPC is gone from the next state.
        if let (Some((at, t)), None) = (self.core, core) {
            if t >= 598.0 {
                self.throw(at);
            }
        }
        self.core = core;
        self.white += (light - self.white).clamp(-0.02, 0.02);
        rings
    }

    fn blast(&mut self, v: &WorldView, core: [f32; 2]) -> Option<Ring> {
        let r = &mut self.rand;
        let d = [r.next_float() * 2.0 - 1.0, r.next_float() * 2.0 - 1.0];
        let l = d[0].hypot(d[1]).max(f32::MIN_POSITIVE);
        let far = 20.0 + r.next_float() * 400.0;
        let at = [core[0] + d[0] / l * far, core[1] + d[1] / l * far];
        let ring = Ring { at, points: r.next_range(6, 19) as f32, first: std::f32::consts::TAU * r.next_float(), speed: 1.0 + r.next_float() * 2.0, scale: 1.0 + r.next_float(), fade_in: 0.4 + r.next_float() };
        let (x, y) = ((at[0] / 16.0) as i32, (at[1] / 16.0) as i32);
        if x < 0 || y < 0 || x >= v.world.width as i32 || y >= v.world.height as i32 {
            return None;
        }
        let t = v.world.tile(x, y);
        let id = t.tile_type as u32;
        use trs_world::tables::main::{TILE_SOLID, TILE_SOLID_TOP};
        if t.active() && !t.in_active() && TILE_SOLID.has(id) && !TILE_SOLID_TOP.has(id) {
            return None;
        }
        self.blasts.push(Blast { at, count: 0, speed: r.next_range(2, 4) });
        Some(ring)
    }

    fn throw(&mut self, core: [f32; 2]) {
        use std::f32::consts::PI;
        let seed = self.rand.next_max(100);
        let mut r = UnifiedRandom::new(seed);
        for (what, (_, from, speed)) in PIECES.iter().enumerate() {
            let d = turned_up(r.next_float() * (PI / 2.0) - PI / 4.0 + PI);
            let turn = r.next_float() * 0.1 - 0.05;
            self.pieces.push(Piece { what, at: [core[0] + from[0], core[1] + from[1]], velocity: [d[0] * speed, d[1] * speed], rot: 0.0, turn });
        }
    }

    pub fn active(&self) -> bool {
        self.core.is_some() || !self.pieces.is_empty()
    }

    /// `DrawPieces`, `DrawExplosions`: behind the tiles that are not solid.
    pub fn draw(&mut self, v: &WorldView, px: (u32, u32), content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>, out: &mut Vec<Sprite>) {
        if !self.active() && self.blasts.is_empty() {
            return;
        }
        for (slot, name) in self.tex.iter_mut().zip(SHEETS) {
            if slot.is_none() {
                *slot = content.texture(&format!("Images/Misc/MoonExplosion/{name}"), renderer).and_then(|id| size_of(id).map(|(w, h)| (id, (w as i32, h as i32))));
            }
        }
        let (cam, w, h) = Effects::screen(v, px);
        let seen = |at: [f32; 2]| at[0] >= cam.x - 500.0 && at[0] < cam.x + w as f32 + 500.0 && at[1] >= cam.y - 500.0 && at[1] < cam.y + h as f32 + 500.0;
        let nw = v.env.light.clone().map(|light| NativeWorld::new(&v.world, light));
        // The mean of the light of 11 x 11 tiles.
        let light = |at: [f32; 2]| {
            let Some(nw) = &nw else { return [1.0; 4] };
            let (x, y) = ((at[0] / 16.0) as i32, (at[1] / 16.0) as i32);
            let mut sum = [0f32; 3];
            for (i, j) in (-5..=5).flat_map(|i| (-5..=5).map(move |j| (i, j))) {
                let c = DustWorld::light_color(nw, x + i, y + j);
                sum = [sum[0] + c.r as f32, sum[1] + c.g as f32, sum[2] + c.b as f32];
            }
            let [r, g, b] = sum.map(|s| s / 121.0 / 255.0);
            [r, g, b, 1.0]
        };
        let mut all = Vec::new();
        let mut put = |tex: TextureId, src: [f32; 4], at: [f32; 2], color: [f32; 4], rot: f32, origin: [f32; 2]| {
            let mut s = Sprite::image(tex, at[0] - cam.x, at[1] - cam.y, src[2], src[3]);
            (s.color, s.src, s.rot, s.origin) = (color, src, rot, origin);
            all.push(s);
        };
        for p in self.pieces.iter().filter(|p| seen(p.at)) {
            if let Some((tex, (w, h))) = self.tex[p.what] {
                put(tex, [0.0, 0.0, w as f32, h as f32], p.at, light(p.at), p.rot, PIECES[p.what].0);
            }
        }
        for b in self.blasts.iter().filter(|b| seen(b.at)) {
            if let Some((tex, (w, h))) = self.tex[EXPLOSION] {
                let (w, h) = (w as f32, (h / 7) as f32);
                put(tex, [0.0, h * (b.count / b.speed) as f32, w, h], b.at, [1.0, 1.0, 1.0, 127.0 / 255.0], 0.0, [w / 2.0, h / 2.0]);
            }
        }
        out.extend(zoomed(all, v.zoom));
    }

    /// `DrawWhite`.
    pub fn draw_white(&self, px: (u32, u32), out: &mut Vec<Sprite>) {
        if self.white > 0.0 {
            out.push(Sprite::solid(-2.0, -2.0, px.0 as f32 + 4.0, px.1 as f32 + 4.0, [1.0, 1.0, 1.0, self.white]));
        }
    }
}

/// The dust of a ring: what to spawn and the speed each has after.
pub fn ring_dust(r: &Ring, rand: &mut UnifiedRandom) -> Vec<(Spawn, [f32; 2], f32)> {
    let step = std::f32::consts::TAU / r.points;
    (0..(r.points * 2.0) as i32)
        .map(|i| {
            let d = turned_up(r.first + step * i as f32);
            let k = r.speed * (rand.next_float() * 1.6 + 1.6);
            (Spawn { scale: r.scale, ..Spawn::at(Vec2::new(r.at[0], r.at[1]), 229) }, [d[0] * k, d[1] * k], r.fade_in)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_asked_for_follows_the_states() {
        assert_eq!(wanted(398, [2.0, 540.0, 0.0, 0.0]), Some(0.5));
        assert_eq!(wanted(398, [-1.0, 45.0, 0.0, 0.0]), Some(1.0));
        assert_eq!((wanted(398, [0.0, 10.0, 0.0, 0.0]), wanted(398, [2.0, 100.0, 0.0, 0.0])), (None, None));
    }

    #[test]
    fn the_pieces_fly_up_first() {
        let mut d = Drama::default();
        d.throw([5000.0, 5000.0]);
        assert_eq!(d.pieces.len(), 4);
        assert!(d.pieces.iter().all(|p| p.velocity[1] < 0.0));
    }
}
