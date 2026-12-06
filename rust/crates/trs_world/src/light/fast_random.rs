//! `Terraria.Utilities.FastRandom`: a 48-bit linear congruential generator (Java's constants). Lighting's flicker and
//! water decay jitter draw from it.

const MULTIPLIER: u64 = 25214903917;
const ADD: u64 = 11;
const MASK: u64 = 0xFFFF_FFFF_FFFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastRandom {
    pub seed: u64,
}

fn next_seed(seed: u64) -> u64 {
    seed.wrapping_mul(MULTIPLIER).wrapping_add(ADD) & MASK
}

impl FastRandom {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// `WithModifier(ulong)`.
    pub fn with_modifier(&self, modifier: u64) -> Self {
        Self { seed: next_seed(modifier) ^ self.seed }
    }

    /// `WithModifier(int x, int y)`: `(ulong)(x + 2654435769u + ((long)y << 6)) + ((ulong)y >> 2)`, with C#'s widening
    /// (int + uint is long; `(ulong)y` sign-extends a negative y).
    pub fn with_modifier_xy(&self, x: i32, y: i32) -> Self {
        let a = (x as i64 + 2_654_435_769i64 + ((y as i64) << 6)) as u64;
        self.with_modifier(a.wrapping_add((y as i64 as u64) >> 2))
    }

    /// `NextSeed()`.
    pub fn advance(&mut self) {
        self.seed = next_seed(self.seed);
    }

    fn next_bits(&mut self, bits: u32) -> i32 {
        self.seed = next_seed(self.seed);
        (self.seed >> (48 - bits)) as i32
    }

    /// `NextFloat()`.
    pub fn next_float(&mut self) -> f32 {
        self.next_bits(24) as f32 * 5.960_464_5e-8
    }

    /// `Next(max)`.
    pub fn next_max(&mut self, max: i32) -> i32 {
        if (max & max.wrapping_neg()) == max {
            return ((max as i64 * self.next_bits(31) as i64) >> 31) as i32;
        }
        loop {
            let num = self.next_bits(31);
            let num2 = num % max;
            if num.wrapping_sub(num2).wrapping_add(max - 1) >= 0 {
                return num2;
            }
        }
    }

    /// `Next(min, max)`.
    pub fn next_range(&mut self, min: i32, max: i32) -> i32 {
        self.next_max(max - min) + min
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_lcg() {
        // Java's java.util.Random with the same scrambled-free seed: seed' = seed * 0x5DEECE66D + 0xB mod 2^48.
        let mut r = FastRandom::new(1);
        r.advance();
        assert_eq!(r.seed, 25214903917 + 11);
        // Next(4) is a power of two: (4 * bits31) >> 31.
        let mut a = FastRandom::new(42);
        let mut b = FastRandom::new(42);
        let bits = b.next_bits(31) as i64;
        assert_eq!(a.next_max(4) as i64, (4 * bits) >> 31);
        // Modifiers are deterministic and differ by position.
        let base = FastRandom::new(7);
        assert_eq!(base.with_modifier_xy(10, 20), base.with_modifier_xy(10, 20));
        assert_ne!(base.with_modifier_xy(10, 20), base.with_modifier_xy(11, 20));
        let _ = base.with_modifier_xy(-3, -5);
    }
}
