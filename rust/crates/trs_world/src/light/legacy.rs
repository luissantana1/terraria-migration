//! `Terraria.Graphics.Light.LegacyLighting`: the engine behind the lighting modes White, Retro and Trippy. The scan is the colour engine's;
//! the light then spreads in four sweeps over the drawn frames (two up and down, two left and right), and the finished map is shown.
//!
//! The original keeps the shown map by place on the screen and moves it along with the camera; here it is kept by tile, so nothing is moved.

use super::engine::Rect;
use super::map::{LightMap, Mask, CUTOFF};
use super::scanner::Scanner;
use super::{FastRandom, LightEnv};
use crate::draw::DrawEnv;
use crate::World;

/// `LightMode`, in the original's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightMode {
    White,
    Retro,
    Trippy,
    #[default]
    Color,
}

impl LightMode {
    pub const ALL: [LightMode; 4] = [LightMode::White, LightMode::Retro, LightMode::Trippy, LightMode::Color];

    /// `!Lighting.NotRetro`: blocks, walls and water in one colour a tile, and no screen filters.
    pub fn retro(self) -> bool {
        matches!(self, LightMode::Retro | LightMode::Trippy)
    }

    /// How far the lit area goes past the screen's tiles, on each side.
    pub fn pad(self) -> i32 {
        if self == LightMode::Color { 28 } else { self.margins().0 }
    }

    /// `Lighting.OffScreenTiles` and `_offScreenTiles2`.
    fn margins(self) -> (i32, i32) {
        if self.retro() { (23, 18) } else { (40, 34) }
    }
}

/// `RenderPhases`.
const PHASES: i32 = 4;

pub struct Legacy {
    map: LightMap,
    /// The screen's tiles, and the same with the margin: what `map` covers.
    asked: Rect,
    area: Rect,
    /// `Main.renderCount`.
    count: i32,
    swipe_random: FastRandom,
    blue_wave: f32,
    blue_dir: f32,
}

/// How much a sweep's light loses in a cell.
struct Loss {
    air: f32,
    solid: f32,
    cracked: f32,
    wet: [f32; 3],
    honey: f32,
}

impl Legacy {
    pub fn new(seed: u64) -> Self {
        Self { map: LightMap::new(seed), asked: Rect::default(), area: Rect::default(), count: PHASES, swipe_random: FastRandom::new(seed), blue_wave: 1.0, blue_dir: 1.0 }
    }

    /// `ProcessArea` of one drawn frame. True when a map is finished ([`Self::show`]). `lights` are the ones of the last update.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, mode: LightMode, w: &World, env: &DrawEnv, le: &LightEnv, scanner: &mut Scanner, area: Rect, lights: &mut dyn FnMut() -> Vec<(i32, i32, [f32; 3])>) -> bool {
        self.count += 1;
        match self.count {
            1 => {
                self.sweep(mode, le, 1);
                self.sweep(mode, le, 2);
            }
            2 => {
                self.sweep(mode, le, 3);
                return true;
            }
            n if n > PHASES => {
                self.start(mode, w, env, le, scanner, area, &lights());
                self.count = 0;
                self.sweep(mode, le, 0);
            }
            _ => {}
        }
        false
    }

    /// A finished map at once (the first frame, and after a change of the mode).
    #[allow(clippy::too_many_arguments)]
    pub fn whole(&mut self, mode: LightMode, w: &World, env: &DrawEnv, le: &LightEnv, scanner: &mut Scanner, area: Rect, lights: &[(i32, i32, [f32; 3])]) {
        self.start(mode, w, env, le, scanner, area, lights);
        (0..4).for_each(|i| self.sweep(mode, le, i));
        self.count = 2;
    }

    /// `CopyFullyProcessedDataOver`.
    pub fn show(&self, out: &mut LightMap, out_area: &mut Rect) {
        *out_area = self.area;
        let (w, h) = (self.area.w as usize, self.area.h as usize);
        out.set_size(w, h);
        for x in 0..w {
            let from = self.map.index(x, 0);
            out.colors[x * h..(x + 1) * h].copy_from_slice(&self.map.colors[from..from + h]);
        }
    }

    /// `PreRenderPhase`, up to its first sweep.
    #[allow(clippy::too_many_arguments)]
    fn start(&mut self, mode: LightMode, w: &World, env: &DrawEnv, le: &LightEnv, scanner: &mut Scanner, area: Rect, lights: &[(i32, i32, [f32; 3])]) {
        let m = mode.margins().0;
        self.asked = area;
        self.area = Rect { x: area.x - m, y: area.y - m, w: area.w + 2 * m, h: area.h + 2 * m };
        let a = self.area;
        // One more on both sides: a sweep looks at the cell after its last.
        self.map.set_size(a.w as usize + 1, a.h as usize + 1);
        self.map.colors.fill([0.0; 3]);
        self.map.mask.fill(Mask::None);
        scanner.update();
        scanner.export_to(w, env, le, a.x, a.y, a.w, a.h, &mut self.map);
        for &(x, y, c) in lights {
            if a.contains(x, y) {
                let (x, y) = ((x - a.x) as usize, (y - a.y) as usize);
                let mut v = self.map.get(x, y);
                // Without colours a light counts by its mean, before the brighter one is taken.
                if mode != LightMode::Trippy {
                    v = [mean(v); 3];
                }
                let c = if mode == LightMode::Trippy { c } else { [mean(c); 3] };
                self.map.set(x, y, std::array::from_fn(|k| v[k].max(c[k])));
            }
        }
        if mode != LightMode::Trippy {
            self.map.colors.iter_mut().for_each(|c| *c = [mean(*c); 3]);
        }
    }

    /// The rates of `DoColors`, new in every call.
    fn loss(&mut self, mode: LightMode, le: &LightEnv) -> Loss {
        let effects = [(le.night_vision, [1.03, 1.03], [-0.013, -0.04]), (le.blind, [0.95, 0.95], [0.03, 0.06]), (le.blackout, [0.85, 0.85], [0.09, 0.18]), (le.head_covered, [0.85, 0.85], [0.09, 0.18])];
        if mode.retro() {
            let (mut air, mut solid, mut cracked) = (0.04f32, 0.16f32, 0.08f32);
            for (_, _, [a, s]) in effects.iter().filter(|e| e.0) {
                air += a;
                solid += s;
                cracked += s;
            }
            // Blue takes the way through the air also in water.
            return Loss { air, solid, cracked, wet: [air * 1.2, air * 1.1, air], honey: air * 1.2 };
        }
        self.blue_wave += self.blue_dir * 0.0001;
        if self.blue_wave > 1.0 {
            (self.blue_wave, self.blue_dir) = (1.0, -1.0);
        } else if self.blue_wave < 0.97 {
            (self.blue_wave, self.blue_dir) = (0.97, 1.0);
        }
        let (mut air, mut solid, mut cracked) = (0.9f32, 0.54f32, 0.8f32);
        let wet = 0.95 * air * self.blue_wave;
        // The honey's rate is left over from the start, when the engine still counted in colours.
        let honey = 0.75 * 0.91;
        for (_, [a, s], _) in effects.iter().filter(|e| e.0) {
            air *= a;
            solid *= s;
            cracked *= s;
        }
        Loss { air, solid, cracked, wet: [wet; 3], honey }
    }

    /// One pass of `DoColors`: 0 and 2 along the columns, 1 and 3 along the rows, there and back.
    fn sweep(&mut self, mode: LightMode, le: &LightEnv, pass: i32) {
        // The original takes its rates once for passes 1 and 2; the wave's step between them is a ten thousandth.
        let loss = self.loss(mode, le);
        let (m, m2) = mode.margins();
        let (w, h) = (self.asked.w, self.asked.h);
        let edge = if pass < 2 { 0 } else { m - m2 };
        let columns = pass % 2 == 0;
        let (outer, inner) = if columns { (w, h) } else { (h, w) };
        let stride = self.map.height;
        let at = |o: i32, i: i32| if columns { o as usize * stride + i as usize } else { i as usize * stride + o as usize };
        let there = (edge, m + inner + PHASES);
        let back = (2 * m + inner - edge, m - PHASES);
        for (start, end, step) in [(there.0, there.1, 1), (back.0, back.1, -1)] {
            for o in edge..2 * m + outer - edge {
                let mut carry = [0.0f32; 3];
                let mut i = start;
                while i != end {
                    let mask = self.map.mask[at(o, i)];
                    if mode == LightMode::White {
                        let next = self.map.colors[at(o, i + step)][0];
                        let cell = &mut self.map.colors[at(o, i)];
                        if white(cell, &mut carry[0]) && next <= carry[0] {
                            let jitter = |r: &FastRandom| r.with_modifier((o * 1000 + i) as u64).next_range(98, 100) as f32 * 0.01;
                            carry[0] *= match mask {
                                Mask::Solid => loss.solid,
                                Mask::CrackedBricks => loss.cracked,
                                Mask::Water => loss.wet[0] * jitter(&self.swipe_random),
                                Mask::Honey => loss.honey * jitter(&self.swipe_random),
                                Mask::None => loss.air,
                            };
                        }
                    } else {
                        let cell = &mut self.map.colors[at(o, i)];
                        let colours = if mode == LightMode::Trippy { 3 } else { 1 };
                        for k in 0..colours {
                            if cell[k] > carry[k] {
                                carry[k] = cell[k];
                            } else if carry[k] <= 0.0 {
                                continue;
                            } else {
                                cell[k] = carry[k];
                            }
                            carry[k] -= match mask {
                                // In colours a wall costs its own and the air's.
                                Mask::Solid if colours == 3 => loss.solid + loss.air,
                                Mask::Solid => loss.solid,
                                Mask::CrackedBricks => loss.cracked,
                                Mask::Water | Mask::Honey => loss.wet[k],
                                Mask::None => loss.air,
                            };
                        }
                        if colours == 1 {
                            *cell = [cell[0]; 3];
                        }
                    }
                    i += step;
                }
            }
        }
        self.swipe_random.advance();
    }
}

/// White's meeting of a cell and the light that comes along; false when there is none to carry on.
fn white(cell: &mut [f32; 3], carry: &mut f32) -> bool {
    if cell[0] > *carry {
        *carry = cell[0];
    } else if *carry <= CUTOFF {
        return false;
    } else {
        *cell = [*carry; 3];
    }
    true
}

fn mean(c: [f32; 3]) -> f32 {
    (c[0] + c[1] + c[2]) / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dark world with one light in the middle of the screen.
    fn lit(mode: LightMode, c: [f32; 3]) -> (LightMap, Rect) {
        let mut w = World::new(300, 700); // rows 50 to 500 lie between the sky and hell
        w.world_surface = 50.0;
        let (mut s, le) = (Scanner::new(1), LightEnv::default());
        let mut l = Legacy::new(1);
        l.whole(mode, &w, &DrawEnv::default(), &le, &mut s, Rect { x: 100, y: 100, w: 40, h: 40 }, &[(120, 120, c)]);
        let (mut out, mut a) = (LightMap::new(1), Rect::default());
        l.show(&mut out, &mut a);
        (out, a)
    }

    #[test]
    fn retro_falls_by_a_step_white_by_a_share_and_only_trippy_has_colours() {
        let at = |(m, a): &(LightMap, Rect), x: i32, y: i32| m.get((x - a.x) as usize, (y - a.y) as usize);
        let retro = lit(LightMode::Retro, [1.0, 0.5, 0.0]);
        assert_eq!(retro.1, Rect { x: 77, y: 77, w: 86, h: 86 });
        assert!((at(&retro, 120, 120)[2] - 0.5).abs() < 1e-6, "grey: {:?}", at(&retro, 120, 120));
        assert!((at(&retro, 123, 120)[0] - (0.5 - 3.0 * 0.04)).abs() < 1e-5);
        assert!((at(&retro, 118, 119)[0] - (0.5 - 3.0 * 0.04)).abs() < 1e-5);
        assert_eq!(at(&retro, 120, 135)[0], 0.0);
        let white = lit(LightMode::White, [1.0, 0.5, 0.0]);
        assert!((at(&white, 122, 120)[1] - 0.5 * 0.81).abs() < 1e-5);
        let trippy = lit(LightMode::Trippy, [1.0, 0.5, 0.0]);
        let c = at(&trippy, 121, 120);
        assert!((c[0] - 0.96).abs() < 1e-5 && (c[1] - 0.46).abs() < 1e-5 && c[2] == 0.0, "{c:?}");
    }

    #[test]
    fn a_map_is_finished_every_five_frames() {
        let w = World::new(300, 700);
        let (mut s, le, env) = (Scanner::new(1), LightEnv::default(), DrawEnv::default());
        let mut l = Legacy::new(1);
        let done: Vec<bool> = (0..13).map(|_| l.frame(LightMode::White, &w, &env, &le, &mut s, Rect { x: 100, y: 100, w: 40, h: 40 }, &mut Vec::new)).collect();
        assert_eq!(done.iter().enumerate().filter(|d| *d.1).map(|d| d.0).collect::<Vec<_>>(), [2, 7, 12]);
    }
}
