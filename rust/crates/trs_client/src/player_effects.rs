//! What stands around the players (plan 80, V-3): the ring of the Inferno Potion (Main.cs 65701), the edge of a Paladin's Shield (58505) and the gates
//! of the Potion of Return (`PotionOfReturnGateHelper`).

use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use terraria_rs::sim::snapshot::{player_of, EntitySnap, Snapshot, SNAP_PLAYER};
use trs_present::dust::{DustWorld, Spawn, Vec2};
use trs_present::interp;
use trs_present::npc_draw::{shield_star, Rgba};
use trs_render::{Renderer, Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::content::Content;
use crate::effects::{zoomed, Effects};
use crate::looks::Looks;
use crate::native_world::NativeWorld;
use crate::world_view::WorldView;

const SEED: i32 = 183;
/// `Player.PaladinsShieldRange`.
const SHIELD_RANGE: f32 = 800.0;
const FAVOURITE: Rgba = [255, 231, 69, 255];
const RING: usize = 0;
const STAR: usize = 1;
const SHIELD: usize = 2;
const GATES: [usize; 2] = [3, 4];
const SHEETS: [&str; 5] = ["Images/FlameRing", "Images/Extra_98", "Images/Item_938", "Images/Extra_183", "Images/Extra_184"];

pub struct PlayerEffects {
    tex: [Option<(TextureId, (i32, i32))>; 5],
    /// `flameRingScale` and `flameRingRot` by player.
    rings: BTreeMap<i32, (f32, f32)>,
    rand: UnifiedRandom,
}

impl Default for PlayerEffects {
    fn default() -> Self {
        Self { tex: [None; 5], rings: BTreeMap::new(), rand: UnifiedRandom::new(SEED) }
    }
}

fn mul(c: Rgba, k: f32) -> [f32; 4] {
    c.map(|v| ((v as f32 * k) as i32).clamp(0, 255) as f32 / 255.0)
}

fn dir(a: f32) -> [f32; 2] {
    [f64::from(a).cos() as f32, f64::from(a).sin() as f32]
}

struct Out<'a> {
    cam: Vec2,
    all: &'a mut Vec<Sprite>,
}
impl Out<'_> {
    /// Drawn by its middle.
    fn put(&mut self, tex: (TextureId, (i32, i32)), src: [f32; 4], at: [f32; 2], color: [f32; 4], rot: f32, scale: [f32; 2]) {
        let mut s = Sprite::image(tex.0, at[0] - self.cam.x, at[1] - self.cam.y, src[2] * scale[0], src[3] * scale[1]);
        (s.src, s.color, s.rot, s.origin) = (src, color, rot, [src[2] / 2.0, src[3] / 2.0]);
        self.all.push(s);
    }
}

fn whole(t: (TextureId, (i32, i32))) -> [f32; 4] {
    [0.0, 0.0, t.1 .0 as f32, t.1 .1 as f32]
}

impl PlayerEffects {
    pub fn prepare(&mut self, looks: &Looks, content: &mut Content, renderer: &dyn Renderer, size_of: &dyn Fn(TextureId) -> Option<(u32, u32)>) {
        let any = |f: &dyn Fn(&crate::looks::PlayerLooks) -> bool| looks.players.values().any(f);
        let (ring, shield, gate) = (any(&|p| p.inferno), any(&|p| p.covered || p.covers), any(&|p| p.gate.is_some()));
        for (i, slot) in self.tex.iter_mut().enumerate() {
            let need = match i {
                RING => ring,
                STAR | SHIELD => shield,
                _ => gate,
            };
            if need && slot.is_none() {
                *slot = content.texture(SHEETS[i], renderer).and_then(|id| size_of(id).map(|(w, h)| (id, (w as i32, h as i32))));
            }
        }
    }

    /// The gates (`ReturnGatePlayerRenderer`), before the players. `steps`: the ticks this frame shows for the first time; gives their dust and light.
    #[allow(clippy::type_complexity)]
    pub fn gates(&mut self, snap: &Snapshot, looks: &Looks, v: &WorldView, px: (u32, u32), steps: u32, out: &mut Vec<Sprite>) -> (Vec<(Spawn, [f32; 2], f32)>, Vec<[f32; 2]>) {
        let (cam, _, _) = Effects::screen(v, px);
        let nw = v.env.light.clone().map(|light| NativeWorld::new(&v.world, light));
        let time = snap.world.global_time_wrapped_hourly;
        let counter = v.env.tile_frame_counter.get(&491).copied().unwrap_or(0);
        let (mut all, mut dust, mut lights) = (Vec::new(), Vec::new(), Vec::new());
        for (who, [home, used]) in looks.players.iter().filter_map(|(i, p)| Some((*i, p.gate?))) {
            let opacity = if who == 0 { 1.0 } else { 0.1 };
            // Where the potion was drunk, then home.
            for (exit, at) in [(true, used), (false, home)] {
                let at = [at[0], at[1] - 21.0 - 2.0];
                let k = ((counter as f32 + at[0] + at[1]) % 40.0) as i32 / 5;
                let k = if exit { 7 - k } else { k };
                for _ in 0..steps {
                    lights.push(at);
                    dust.extend(self.gate_dust(at, exit));
                }
                let Some(tex) = self.tex[GATES[exit as usize]] else { continue };
                let h = tex.1 .1 / 8;
                let src = [0.0, (h * k) as f32, tex.1 .0 as f32, h as f32];
                let light = nw.as_ref().map_or([255; 3], |nw| {
                    let c = DustWorld::light_color(nw, (at[0] / 16.0) as i32, (at[1] / 16.0) as i32);
                    [c.r, c.g, c.b]
                });
                let [r, g, b] = light.map(|c| (c as f32 + (255.0 - c as f32) * 0.5) as u8);
                let mut o = Out { cam, all: &mut all };
                o.put(tex, src, at, mul([r, g, b, 255], opacity), 0.0, [1.0; 2]);
                let x = dir(time / 5.0 * TAU)[0];
                for i in 0..3 {
                    let d = dir((time / 5.0 + i as f32 * 0.34) * TAU);
                    let far = x + 2.0;
                    o.put(tex, src, [at[0] + d[0] * far, at[1] + d[1] * far], mul([127, 50, 127, 0], opacity * (x * 0.1 + 0.3)), 0.0, [1.1; 2]);
                }
            }
        }
        out.extend(zoomed(all, v.zoom));
        (dust, lights)
    }

    /// `SpawnReturnPortalDust`.
    fn gate_dust(&mut self, at: [f32; 2], exit: bool) -> Option<(Spawn, [f32; 2], f32)> {
        let r = &mut self.rand;
        if r.next_max(3) != 0 {
            return None;
        }
        let dark = r.next_max(2) != 0;
        let a = r.next_double() as f32 * TAU;
        let v = [-(f64::from(a).sin() as f32) * 0.5, f64::from(a).cos() as f32];
        let len = v[0].hypot(v[1]);
        let violet = if r.next_max(2) == 0 { 86 } else { 88 };
        let turned = |a: f32, k: f32| {
            let d = dir(a);
            [(v[0] * d[0] - v[1] * d[1]) * k, (v[0] * d[1] + v[1] * d[0]) * k]
        };
        let (kind, at, speed) = if exit {
            (violet, [at[0] + v[0] * 20.0, at[1] + v[1] * 20.0], turned(-PI / 4.0, 2.0))
        } else {
            let (kind, far, w) = if dark { (240, r.next_range(5, 10), turned(-PI / 2.0, 3.0)) } else { (violet, r.next_range(10, 21), turned(PI / 2.0, 2.0)) };
            let far = far as f32 / len;
            (kind, [at[0] - v[0] * far + w[0] * 10.0, at[1] - v[1] * far + w[1] * 10.0], [-w[0], -w[1]])
        };
        Some((Spawn { scale: 0.5 + r.next_float(), ..Spawn::at(Vec2::new(at[0], at[1]), kind) }, speed, 0.5))
    }

    /// `DrawInfernoRings`, then the shields' edges: over the front water.
    pub fn over(&mut self, snap: &Snapshot, looks: &Looks, v: &WorldView, px: (u32, u32), between: f32, out: &mut Vec<Sprite>) {
        let (cam, _, _) = Effects::screen(v, px);
        let mut all = Vec::new();
        let mut o = Out { cam, all: &mut all };
        let middle = |e: &EntitySnap| {
            let p = interp::position([e.prev_x, e.prev_y], [e.x, e.y], between);
            [p[0] + e.width as f32 / 2.0, p[1] + e.height as f32 / 2.0]
        };
        let rows = || snap.entities.iter().filter(|e| e.kind == SNAP_PLAYER);
        for e in rows().filter(|e| looks.players.get(&{ e.index }).is_some_and(|p| p.inferno)) {
            let (Some(tex), false) = (self.tex[RING], player_of(&snap.players, e.index).is_some_and(|p| p.dead != 0)) else { continue };
            let (scale, rot) = self.rings.entry(e.index).or_insert((1.0, 0.0));
            *scale += 0.004;
            if *scale >= 1.0 {
                *scale = 0.8;
            }
            *rot = (*rot + 0.05) % TAU;
            for j in 0..3 {
                let mut k = *scale + 0.1 * j as f32;
                if k > 1.0 {
                    k -= 0.2;
                }
                let a = 0.8 * (1.0 - (k - 0.9).abs() * 10.0);
                let c = [a, a, a, a / 2.0].map(|v| v.clamp(0.0, 1.0));
                o.put(tex, [0.0, 400.0 * j as f32, 400.0, 400.0], middle(e), c, *rot + PI / 3.0 * j as f32, [k; 2]);
            }
        }
        if let Some(local) = rows().find(|e| e.index == 0).map(middle) {
            for e in rows() {
                let Some(l) = looks.players.get(&{ e.index }) else { continue };
                let other = middle(e);
                if l.covered {
                    self.shield(local, other, &mut o);
                }
                if l.covers {
                    self.shield(other, local, &mut o);
                }
            }
        }
        out.extend(zoomed(all, v.zoom));
    }

    /// `DrawPaladinsShieldBoundary`: near the edge of the range of `from`, seen at `to`.
    fn shield(&self, from: [f32; 2], to: [f32; 2], o: &mut Out) {
        let (Some(star), Some(item)) = (self.tex[STAR], self.tex[SHIELD]) else { return };
        let d = [to[0] - from[0], to[1] - from[1]];
        let far = d[0].hypot(d[1]);
        let inside = far < SHIELD_RANGE;
        let k = (1.0 - (far - SHIELD_RANGE).abs() / (SHIELD_RANGE * 0.15)).clamp(0.0, 1.0);
        if k <= 0.0 {
            return;
        }
        let a = f64::from(d[1]).atan2(f64::from(d[0])) as f32;
        let faint = if inside { 0.5 } else { 0.25 };
        for (spread, color, alpha, scale) in [(0.5, FAVOURITE, 0.33 * k, 1.0), (1.0, [255; 4], k * 0.33 * faint, 0.5)] {
            for i in -2..=2 {
                let a = a + TAU * i as f32 * 0.005 * spread;
                let r = dir(a);
                o.put(star, whole(star), [from[0] + r[0] * SHIELD_RANGE, from[1] + r[1] * SHIELD_RANGE], mul(color, alpha), a, [0.5 * scale, 1.5 * scale]);
            }
        }
        shield_star(star, [to[0] - o.cam.x, to[1] - o.cam.y], faint, FAVOURITE, k, o.all);
        let back = (SHIELD_RANGE - far).min(0.0);
        let r = dir(a);
        let [red, green, blue, _] = FAVOURITE;
        o.put(item, whole(item), [to[0] + r[0] * back, to[1] + r[1] * back], mul([red, green, blue, 200], k), 0.0, [if inside { 1.5 } else { 1.0 }; 2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shield_shows_only_near_its_edge() {
        let mut fx = PlayerEffects::default();
        fx.tex = [Some((TextureId(1), (10, 10))); 5];
        let count = |to: f32| {
            let mut all = Vec::new();
            fx.shield([0.0; 2], [to, 0.0], &mut Out { cam: Vec2::new(0.0, 0.0), all: &mut all });
            all.len()
        };
        assert_eq!((count(100.0), count(600.0)), (0, 0));
        assert!(count(790.0) > 11);
    }
}
