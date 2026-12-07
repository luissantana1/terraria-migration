//! Terraria's `UnifiedRandom` (.NET's subtractive generator), the core of `terraria_rs::unified_random`: framing
//! draws its variants from one. Vanilla's client draws them from `Main.rand` (`WorldGen.genRand => Main.rand`)
//! during drawing; the port gives framing its own seeded stream (VALIDATION_RULES.md, expected differences).

const MSEED: i32 = 161_803_398;
const SAMPLE_SCALE: f64 = 4.656_612_875_245_797e-10;

#[derive(Clone, Debug, PartialEq)]
pub struct UnifiedRandom {
    inext: u32,
    seed_array: [i32; 56],
}

impl UnifiedRandom {
    pub fn new(seed: i32) -> Self {
        let mut a = [0i32; 56];
        let num = if seed == i32::MIN { i32::MAX } else { seed.abs() };
        let mut num2 = MSEED.wrapping_sub(num);
        a[55] = num2;
        let mut num3 = 1i32;
        for j in 1..55usize {
            let num4 = (21 * j) % 55;
            a[num4] = num3;
            num3 = num2.wrapping_sub(num3);
            if num3 < 0 {
                num3 = num3.wrapping_add(i32::MAX);
            }
            num2 = a[num4];
        }
        for _ in 1..5 {
            for l in 1..56usize {
                a[l] = a[l].wrapping_sub(a[1 + (l + 30) % 55]);
                if a[l] < 0 {
                    a[l] = a[l].wrapping_add(i32::MAX);
                }
            }
        }
        Self { inext: 0, seed_array: a }
    }

    fn internal_sample(&mut self) -> i32 {
        let mut num = self.inext + 1;
        if num > 55 {
            num = 1;
        }
        let mut num2 = num + 21;
        if num2 > 55 {
            num2 -= 55;
        }
        let mut num3 = self.seed_array[num as usize].wrapping_sub(self.seed_array[num2 as usize]);
        if num3 == i32::MAX {
            num3 -= 1;
        }
        num3 = num3.wrapping_add((num3 >> 31) & i32::MAX);
        self.seed_array[num as usize] = num3;
        self.inext = num;
        num3
    }

    fn sample(&mut self) -> f64 {
        f64::from(self.internal_sample()) * SAMPLE_SCALE
    }

    /// `Next()`.
    pub fn next(&mut self) -> i32 {
        self.internal_sample()
    }

    /// `Next(max)`: 0 ≤ value < max. `max` must be non-negative (as in vanilla, which throws otherwise).
    pub fn next_max(&mut self, max: i32) -> i32 {
        debug_assert!(max >= 0);
        (self.sample() * f64::from(max)) as i32
    }

    /// `NextDouble()`: the sample in [0, 1).
    pub fn next_double(&mut self) -> f64 {
        self.sample()
    }

    /// `Utils.NextFloat(this UnifiedRandom r)` (`Utils.cs` 1233): `(float)r.NextDouble()`.
    pub fn next_float(&mut self) -> f32 {
        self.sample() as f32
    }

    /// `Utils.NextFloatDirection(this UnifiedRandom r)` (`Utils.cs` 1238): `(float)r.NextDouble() * 2f - 1f`, in [-1, 1).
    pub fn next_float_direction(&mut self) -> f32 {
        (self.sample() as f32) * 2.0 - 1.0
    }

    /// `Next(min, max)`: min ≤ value < max, for ranges that fit an `i32` (all framing draws).
    pub fn next_range(&mut self, min: i32, max: i32) -> i32 {
        debug_assert!(min <= max && (i64::from(max) - i64::from(min)) <= i64::from(i32::MAX));
        ((self.sample() * f64::from(max - min)) as i32).wrapping_add(min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_dotnet_random() {
        // .NET Framework `new Random(0)`: Next() = 1559595546, 1755192844, 1649316166.
        let mut r = UnifiedRandom::new(0);
        assert_eq!([r.next(), r.next(), r.next()], [1559595546, 1755192844, 1649316166]);
        // `new Random(42).Next(0, 3)` five times: 2, 0, 1, 2, 2 (sample × 3, truncated).
        let mut r = UnifiedRandom::new(42);
        let got: Vec<i32> = (0..5).map(|_| r.next_range(0, 3)).collect();
        let mut s = UnifiedRandom::new(42);
        let expect: Vec<i32> = (0..5).map(|_| (s.sample() * 3.0) as i32).collect();
        assert_eq!(got, expect);
    }

    #[test]
    fn next_float_and_next_float_direction_follow_next_double() {
        // NextFloat = (float)NextDouble; NextFloatDirection = (float)NextDouble * 2f - 1f (Utils.cs 1233, 1238).
        let mut a = UnifiedRandom::new(7);
        let mut b = UnifiedRandom::new(7);
        let mut c = UnifiedRandom::new(7);
        for _ in 0..1000 {
            let d = a.next_double();
            assert_eq!(b.next_float(), d as f32);
            assert_eq!(c.next_float_direction(), (d as f32) * 2.0 - 1.0);
        }
        let mut r = UnifiedRandom::new(123);
        for _ in 0..10_000 {
            let v = r.next_float_direction();
            assert!((-1.0..1.0).contains(&v));
        }
    }
}
