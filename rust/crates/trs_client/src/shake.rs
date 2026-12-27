//! What moves the camera and darkens the screen (plan 80, V-10): `CameraModifierStack` with its punches, `ScreenDarkness` (Duke Fishron, the
//! Wall of Flesh) and `ScreenObstruction` (something over the player's eyes, the dungeon's curse). The game's code asks for the punches only
//! where it draws, so the window derives Deerclops' from its `ai` (NPC.cs 44697-45013).

use std::collections::HashMap;

use terraria_rs::sim::snapshot::{Snapshot, SNAP_NPC};
use trs_render::{Sprite, TextureId};
use trs_world::rng::UnifiedRandom;

use crate::looks::Own;

const FISHRON: i32 = 370;
const WALL: i32 = 113;
const DEERCLOPS: i32 = 668;
/// `PortableStoolUsage.HeightBoost` of the step stool.
const STOOL: f32 = 26.0;

/// `PunchCameraModifier`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Punch {
    pub name: &'static str,
    pub at: [f32; 2],
    pub dir: [f32; 2],
    pub strength: f32,
    pub cycles: f32,
    pub frames: f32,
    pub falloff: f32,
}

fn remap(v: f32, from: f32, to: f32, a: f32, b: f32) -> f32 {
    a + (b - a) * ((v - from) / (to - from)).clamp(0.0, 1.0)
}

fn toward(v: &mut f32, to: f32, by: f32) {
    *v += (to - *v).clamp(-by, by);
}

pub struct Camera {
    punches: Vec<(Punch, f32)>,
    /// How far the camera still is below the player who left the stool.
    stool: f32,
    on_stool: bool,
    /// Deerclops' `ai[0]` and `ai[1]` as last seen.
    deer: HashMap<i32, (f32, f32)>,
    rand: UnifiedRandom,
    dark: f32,
    front: [f32; 3],
    veil: f32,
    veil_speed: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { punches: vec![], stool: 0.0, on_stool: false, deer: HashMap::new(), rand: UnifiedRandom::new(1337), dark: 0.0, front: [0.0, 0.0, 120.0 / 255.0], veil: 0.0, veil_speed: 0.1 }
    }
}

/// The ticks of `ai[1]` in (`from`, `to`] at which Deerclops' state `state` shakes the ground: up or down and 30 frames, or any way and 20.
fn deer_shakes(state: f32, from: f32, to: f32) -> Option<([f32; 2], bool)> {
    let passed = |t: f32| from < t && t <= to;
    match state as i32 {
        1 => passed(36.0).then_some(([0.0, 1.0], false)),
        2 => passed(32.0).then_some(([0.0, -1.0], false)),
        4 => passed(56.0).then_some(([0.0, 1.0], false)),
        3 | 5 | 7 | 8 => ((from.max(27.0) as i32 + 1)..=to as i32).any(|t| t % 4 == 0).then_some(([0.0; 2], true)),
        _ => None,
    }
}

impl Camera {
    /// `CameraModifiers.Add`: one of a name at a time.
    pub fn add(&mut self, p: Punch) {
        self.punches.retain(|q| q.0.name != p.name);
        self.punches.push((p, 0.0));
    }

    fn any_way(&mut self) -> [f32; 2] {
        let a = self.rand.next_float() * std::f32::consts::TAU;
        [a.cos(), a.sin()]
    }

    /// `steps` ticks went by. `centre` is the player's middle, `shakes` the option.
    pub fn tick(&mut self, snap: &Snapshot, own: &Own, centre: [f32; 2], stool: bool, rising: bool, strikes: Vec<([f32; 2], [f32; 2], f32)>, shakes: bool, steps: u32) {
        for p in &mut self.punches {
            p.1 += steps as f32;
        }
        self.punches.retain(|p| p.1 < p.0.frames);
        self.stool = (self.stool - 2.0 * steps as f32).max(0.0);
        if self.on_stool && !stool && rising && shakes {
            self.stool = STOOL;
        }
        self.on_stool = stool;

        let mut asked: Vec<Punch> = strikes.into_iter().map(|(at, dir, strength)| Punch { name: "StormLightning", at, dir, strength, cycles: 3.0, frames: 45.0, falloff: 1500.0 }).collect();
        let (mut dark, mut speed) = (0.0, 1.0 / 60.0);
        let mut deer = HashMap::new();
        for r in snap.entities.iter().filter(|r| r.kind == SNAP_NPC) {
            let (ai, at) = (r.ai, [r.x + r.width as f32 / 2.0, r.y + r.height as f32 / 2.0]);
            let far = (at[0] - centre[0]).hypot(at[1] - centre[1]);
            match r.type_ {
                FISHRON if far < 3000.0 && (ai[0] >= 10.0 || (ai[0] == 9.0 && ai[2] > 120.0)) => {
                    (dark, speed, self.front) = (0.95, 0.03, [0.0, 0.0, 36.0 / 255.0]);
                }
                WALL if far < 3000.0 => {
                    (dark, speed, self.front) = (r.local_ai[1] * remap(far, 2000.0, 3000.0, 1.0, 0.0), 1.0, [0.0; 3]);
                }
                DEERCLOPS => {
                    let was = self.deer.get(&{ r.index }).filter(|w| w.0 == ai[0] && w.1 <= ai[1]).map_or(0.0, |w| w.1);
                    if let Some((dir, any)) = deer_shakes(ai[0], was, ai[1]) {
                        let (dir, frames) = if any { (self.any_way(), 20.0) } else { (dir, 30.0) };
                        asked.push(Punch { name: "Deerclops", at, dir, strength: 20.0, cycles: 6.0, frames, falloff: 1000.0 });
                    }
                    deer.insert({ r.index }, (ai[0], ai[1]));
                }
                _ => {}
            }
        }
        self.deer = deer;
        if shakes {
            asked.into_iter().for_each(|p| self.add(p));
        }
        for _ in 0..steps {
            toward(&mut self.dark, dark, speed);
        }

        // `ScreenObstruction.Update`: it leaves as fast as it came.
        let (mut veil, mut speed) = (0.0, 0.1);
        if own.curse > 0 {
            (veil, speed) = ((0.4 * own.curse as f32).min(0.9), 0.01);
        }
        if own.headcovered {
            (veil, speed) = (0.95, 0.3);
        }
        for _ in 0..steps {
            if veil == 0.0 && self.veil != 0.0 {
                speed = self.veil_speed;
            }
            self.veil_speed = speed;
            toward(&mut self.veil, veil, speed);
        }
    }

    /// What the modifiers add to the camera whose middle is `centre`.
    pub fn offset(&self, centre: [f32; 2]) -> [f32; 2] {
        let mut o = [0.0, self.stool];
        for (p, t) in &self.punches {
            let near = if p.falloff < 0.0 { 1.0 } else { remap((p.at[0] - centre[0]).hypot(p.at[1] - centre[1]), 0.0, p.falloff, 1.0, 0.0) };
            let k = (t / 60.0 * p.cycles * std::f32::consts::TAU).cos() * p.strength * remap(*t, 0.0, p.frames, 1.0, 0.0) * near;
            o = [o[0] + p.dir[0] * k, o[1] + p.dir[1] * k];
        }
        o
    }

    /// `ScreenDarkness.DrawBack`: over the background, behind the world.
    pub fn draw_back(&self, px: (u32, u32), out: &mut Vec<Sprite>) {
        if self.dark != 0.0 {
            out.push(Sprite::solid(0.0, 0.0, px.0 as f32, px.1 as f32, [0.0, 0.0, 0.0, self.dark]));
        }
    }

    /// `ScreenDarkness.DrawFront` and `ScreenObstruction.Draw`. `player` is the top left of the player's box in the view, `hole` the picture
    /// with the free place around the player's eyes (`Extra_49`).
    pub fn draw_front(&self, px: (u32, u32), player: [f32; 2], zoom: f32, hole: Option<(TextureId, (u32, u32))>, out: &mut Vec<Sprite>) {
        let (w, h) = (px.0 as f32, px.1 as f32);
        if self.dark != 0.0 {
            // `frontColor * value`: at Duke Fishron the colour is times 0.3, its alpha too.
            let a = if self.front[2] > 0.0 { 0.3 } else { 1.0 };
            let c = [self.front[0], self.front[1], self.front[2], a].map(|c| c * self.dark);
            out.push(Sprite::plain(TextureId::WHITE, [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, w, h], c));
        }
        let Some((id, (tw, _))) = hole.filter(|_| self.veil != 0.0) else { return };
        let n = tw as i32;
        let (iw, ih) = ((n - 20) / 2, (n - 42) / 2 + 5);
        let [l, t, rw, rh] = [player[0].floor() - iw as f32, player[1].floor() - ih as f32 - 10.0, (20 + 2 * iw) as f32, (42 + 2 * ih) as f32].map(|v| v * zoom);
        let c = [0.0, 0.0, 0.0, self.veil];
        // Four strips around the picture, each one corner further.
        for [x0, y0, x1, y1] in [[0.0, 0.0, l + rw, t], [l + rw, 0.0, w, t + rh], [l, t + rh, w, h], [0.0, t, l, h]] {
            let (x0, y0, x1, y1) = (x0.max(0.0), y0.max(0.0), x1.min(w), y1.min(h));
            if x1 > x0 && y1 > y0 {
                out.push(Sprite::solid(x0, y0, x1 - x0, y1 - y0, c));
            }
        }
        out.push(Sprite::plain(id, [0.0, 0.0, tw as f32, tw as f32], [l, t, rw, rh], c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_punch_fades_and_one_of_a_name_stays() {
        let mut c = Camera::default();
        let p = Punch { name: "a", at: [0.0; 2], dir: [1.0, 0.0], strength: 10.0, cycles: 3.0, frames: 45.0, falloff: 100.0 };
        c.add(p);
        c.add(p);
        assert_eq!((c.punches.len(), c.offset([0.0; 2]), c.offset([50.0, 0.0]), c.offset([200.0, 0.0])), (1, [10.0, 0.0], [5.0, 0.0], [0.0; 2]));
        let empty = Snapshot::default();
        c.tick(&empty, &Own::default(), [0.0; 2], false, false, vec![], true, 20);
        assert!((c.offset([0.0; 2])[0] - 10.0 * 25.0 / 45.0).abs() < 0.01, "a whole cycle on");
        c.tick(&empty, &Own::default(), [0.0; 2], false, false, vec![], true, 25);
        assert!(c.punches.is_empty());
    }

    #[test]
    fn deerclops_shakes_at_its_steps() {
        assert!(deer_shakes(1.0, 35.0, 36.0).is_some() && deer_shakes(1.0, 36.0, 37.0).is_none());
        assert!(deer_shakes(3.0, 26.0, 27.0).is_none() && deer_shakes(3.0, 27.0, 28.0).is_some() && deer_shakes(3.0, 28.0, 31.0).is_none());
        assert!(deer_shakes(0.0, 0.0, 99.0).is_none());
    }

    #[test]
    fn a_covered_head_darkens_fast_and_clears_as_fast() {
        let (mut c, empty) = (Camera::default(), Snapshot::default());
        let mut own = Own { headcovered: true, ..Own::default() };
        let mut go = |c: &mut Camera, own: &Own, n| c.tick(&empty, own, [0.0; 2], false, false, vec![], true, n);
        go(&mut c, &own, 4);
        assert_eq!(c.veil, 0.95);
        own.headcovered = false;
        go(&mut c, &own, 1);
        assert!((c.veil - 0.65).abs() < 1e-5);
    }
}
