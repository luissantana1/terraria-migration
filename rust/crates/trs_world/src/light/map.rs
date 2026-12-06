//! `Terraria.Graphics.Light.LightMap`: the light colours and masks of the processed area, column-major
//! (`x * height + y`), and its blur: two passes, each sweeping every column down and up, then every row right and
//! left, carrying a decaying maximum.

use super::FastRandom;

/// `LightMaskMode`: how light decays through a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Mask {
    #[default]
    None = 0,
    Solid = 1,
    Water = 2,
    Honey = 3,
    CrackedBricks = 4,
}

/// Light below this stops spreading along a sweep.
pub const CUTOFF: f32 = 0.0185;

#[derive(Clone, Debug)]
pub struct LightMap {
    pub colors: Vec<[f32; 3]>,
    pub mask: Vec<Mask>,
    pub width: usize,
    pub height: usize,
    pub non_visible_padding: usize,
    pub decay_air: f32,
    pub decay_solid: f32,
    pub decay_cracked_brick: f32,
    pub decay_water: [f32; 3],
    pub decay_honey: [f32; 3],
    /// The water decay jitter's stream (vanilla seeds it at random; tests and the check seed it).
    pub random: FastRandom,
}

/// `Vector3 * float` in f32, as XNA does it.
fn scale3(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

impl LightMap {
    /// vanilla's constructor defaults (203 × 203, the default decay rates).
    pub fn new(seed: u64) -> Self {
        Self {
            colors: vec![[0.0; 3]; 203 * 203],
            mask: vec![Mask::None; 203 * 203],
            width: 203,
            height: 203,
            non_visible_padding: 0,
            decay_air: 0.91,
            decay_solid: 0.56,
            decay_cracked_brick: 0.8,
            decay_water: scale3([0.88, 0.96, 1.015], 0.91),
            decay_honey: scale3([0.75, 0.7, 0.6], 0.91),
            random: FastRandom::new(seed),
        }
    }

    pub fn index(&self, x: usize, y: usize) -> usize {
        x * self.height + y
    }

    /// `SetSize`: grows the buffers when needed; existing contents are left as vanilla leaves them.
    pub fn set_size(&mut self, width: usize, height: usize) {
        if width * height > self.colors.len() {
            self.colors = vec![[0.0; 3]; width * height];
            self.mask = vec![Mask::None; width * height];
        }
        self.width = width;
        self.height = height;
    }

    pub fn get(&self, x: usize, y: usize) -> [f32; 3] {
        self.colors[self.index(x, y)]
    }

    pub fn set(&mut self, x: usize, y: usize, c: [f32; 3]) {
        let i = self.index(x, y);
        self.colors[i] = c;
    }

    /// Each cell's decay factors for this blur (what `BlurLine` multiplies by, per mask), with the water jitter drawn
    /// as vanilla draws it (`_random.WithModifier(index).Next(98, 100)`, the same for both passes). The GPU blur reads
    /// these, so it needs no random numbers of its own.
    pub fn decay_factors(&self) -> Vec<[f32; 3]> {
        (0..self.width * self.height)
            .map(|idx| match self.mask[idx] {
                Mask::None => [self.decay_air; 3],
                Mask::Solid => [self.decay_solid; 3],
                Mask::CrackedBricks => [self.decay_cracked_brick; 3],
                Mask::Water => {
                    let jitter = self.random.with_modifier(idx as u64).next_range(98, 100) as f32 / 100.0;
                    [self.decay_water[0] * jitter, self.decay_water[1] * jitter, self.decay_water[2] * jitter]
                }
                Mask::Honey => self.decay_honey,
            })
            .collect()
    }

    /// The blur with an outside implementation (the GPU's): it gets the colours, the decay factors, the size and the
    /// padding, and must leave the colours as [`Self::blur`] would. The jitter stream advances as in `blur`.
    pub fn blur_with(&mut self, blur: &mut dyn FnMut(&mut [[f32; 3]], &[[f32; 3]], usize, usize, usize)) {
        let decay = self.decay_factors();
        let n = self.width * self.height;
        blur(&mut self.colors[..n], &decay, self.width, self.height, self.non_visible_padding);
        self.random.advance();
    }

    /// `Blur`: two passes, then the jitter stream advances.
    pub fn blur(&mut self) {
        self.blur_pass();
        self.blur_pass();
        self.random.advance();
    }

    /// One pass: columns (down then up), then rows (right then left). Vanilla runs the lines of each half in
    /// parallel; lines are independent, so the serial order gives the same result.
    pub fn blur_pass(&mut self) {
        let (w, h, pad) = (self.width as isize, self.height as isize, self.non_visible_padding as isize);
        for i in 0..w {
            self.blur_line(i * h, i * h + (h - 1 - pad), 1);
            self.blur_line(i * h + (h - 1), i * h + pad, -1);
        }
        for i in 0..h {
            self.blur_line(i, (w - 1 - pad) * h + i, h);
            self.blur_line((w - 1) * h + i, pad * h + i, -h);
        }
    }

    /// `BlurLine(startIndex, endIndex, stride)`.
    pub fn blur_line(&mut self, start: isize, end: isize, stride: isize) {
        let mut carry = [0.0f32; 3];
        let mut stopped = [false; 3];
        let mut i = start;
        while i != end + stride {
            let idx = i as usize;
            let cell = &mut self.colors[idx];
            for k in 0..3 {
                if carry[k] < cell[k] {
                    carry[k] = cell[k];
                    stopped[k] = false;
                } else if !stopped[k] {
                    if carry[k] < CUTOFF {
                        stopped[k] = true;
                    } else {
                        cell[k] = carry[k];
                    }
                }
            }
            if !(stopped[0] && stopped[2] && stopped[1]) {
                let decay = match self.mask[idx] {
                    Mask::None => [self.decay_air; 3],
                    Mask::Solid => [self.decay_solid; 3],
                    Mask::CrackedBricks => [self.decay_cracked_brick; 3],
                    Mask::Water => {
                        let jitter = self.random.with_modifier(idx as u64).next_range(98, 100) as f32 / 100.0;
                        [self.decay_water[0] * jitter, self.decay_water[1] * jitter, self.decay_water[2] * jitter]
                    }
                    Mask::Honey => self.decay_honey,
                };
                for k in 0..3 {
                    if !stopped[k] {
                        carry[k] *= decay[k];
                    }
                }
            }
            i += stride;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_spreads_and_decays_through_air_and_solid() {
        let mut m = LightMap::new(1);
        m.set_size(9, 9);
        for c in m.colors.iter_mut() {
            *c = [0.0; 3];
        }
        m.set(4, 4, [1.0, 0.5, 0.0]);
        let i = m.index(4, 5);
        m.mask[i] = Mask::Solid;
        m.blur_pass();
        // One pass: one step through air along the column (× 0.91), then through the solid cell (× 0.56 more).
        assert!((m.get(4, 3)[0] - 0.91).abs() < 1e-6, "{:?}", m.get(4, 3));
        assert!((m.get(4, 5)[0] - 0.91).abs() < 1e-6, "{:?}", m.get(4, 5));
        assert!((m.get(4, 6)[0] - 0.91 * 0.56).abs() < 1e-6, "{:?}", m.get(4, 6));
        // The second pass finds the way around the solid cell: four air steps (0.91^4) beat the solid step.
        m.blur_pass();
        assert!((m.get(4, 6)[0] - 0.91f32.powi(4)).abs() < 1e-6, "{:?}", m.get(4, 6));
        // Green started at half: same decay chain.
        assert!((m.get(4, 3)[1] - 0.5 * 0.91).abs() < 1e-6);
        // Blue never had light.
        assert_eq!(m.get(4, 3)[2], 0.0);
        // Diagonals come from the row sweep after the column sweep.
        assert!(m.get(5, 3)[0] > 0.0);
    }

    #[test]
    fn faint_light_stops_at_the_cutoff() {
        let mut m = LightMap::new(1);
        m.set_size(40, 1);
        for c in m.colors.iter_mut() {
            *c = [0.0; 3];
        }
        m.set(0, 0, [0.05, 0.0, 0.0]);
        m.blur_pass();
        // 0.05 × 0.91^n falls below 0.0185 after 11 steps; nothing beyond is lit.
        let lit = (0..40).filter(|&x| m.get(x, 0)[0] > 0.0).count();
        assert!(lit <= 12, "{lit} cells lit");
    }
}
