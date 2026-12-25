//! The value types of XNA and ReLogic the generator uses (they are not in the decompiled source, so they are not translated), and `System.Math`.
//! Method names follow the translator's: overloads carry their parameter types.

use crate::struct_val;

/// `ReLogic.Utilities.Vector2D`: a vector of doubles.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Vector2D {
    pub x: f64,
    pub y: f64,
}
struct_val!(Vector2D { x = "X", y = "Y" });

impl Vector2D {
    /// The upper bound first, then the lower one.
    pub fn clamp_vector2_d_vector2_d_vector2_d(a: Self, min: Self, max: Self) -> Self {
        let clamp = |v: f64, lo: f64, hi: f64| {
            let v = if v > hi { hi } else { v };
            if v < lo { lo } else { v }
        };
        Vector2D { x: clamp(a.x, min.x, max.x), y: clamp(a.y, min.y, max.y) }
    }
    #[inline(always)]
    pub fn op_unary_negation(a: Self) -> Self {
        Vector2D { x: -a.x, y: -a.y }
    }
    #[inline(always)]
    pub fn op_implicit(p: Point) -> Self {
        Vector2D { x: p.x as f64, y: p.y as f64 }
    }
    pub fn unit_x() -> Self {
        Vector2D { x: 1.0, y: 0.0 }
    }
    pub fn unit_y() -> Self {
        Vector2D { x: 0.0, y: 1.0 }
    }
    #[inline(always)]
    pub fn op_equality(a: Self, b: Self) -> bool {
        a == b
    }
    #[inline(always)]
    pub fn op_inequality(a: Self, b: Self) -> bool {
        a != b
    }
    #[inline(always)]
    pub fn dot_vector2_d_vector2_d(a: Self, b: Self) -> f64 {
        a.x * b.x + a.y * b.y
    }
    #[inline(always)]
    pub fn cross(a: Self, b: Self) -> f64 {
        a.x * b.y - a.y * b.x
    }
    #[inline(always)]
    pub fn length_squared(self) -> f64 {
        self.x * self.x + self.y * self.y
    }
    pub fn normalize_vector2_d(a: Self) -> Self {
        Self::op_multiply_vector2_d_f64(a, 1.0 / (a.x * a.x + a.y * a.y).sqrt())
    }
    #[inline(always)]
    pub fn new_f64_f64(x: f64, y: f64) -> Self {
        Vector2D { x, y }
    }
    #[inline(always)]
    pub fn distance_vector2_d_vector2_d(a: Self, b: Self) -> f64 {
        let (x, y) = (a.x - b.x, a.y - b.y);
        (x * x + y * y).sqrt()
    }
    #[inline(always)]
    pub fn op_subtraction(a: Self, b: Self) -> Self {
        Vector2D { x: a.x - b.x, y: a.y - b.y }
    }
    #[inline(always)]
    pub fn length(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    #[inline(always)]
    pub fn op_addition(a: Self, b: Self) -> Self {
        Vector2D { x: a.x + b.x, y: a.y + b.y }
    }
    pub fn zero() -> Self {
        Vector2D { x: 0.0, y: 0.0 }
    }
    pub fn one() -> Self {
        Vector2D { x: 1.0, y: 1.0 }
    }
    #[inline(always)]
    pub fn op_multiply_vector2_d_f64(a: Self, k: f64) -> Self {
        Vector2D { x: a.x * k, y: a.y * k }
    }
    #[inline(always)]
    pub fn op_multiply_f64_vector2_d(k: f64, a: Self) -> Self {
        Self::op_multiply_vector2_d_f64(a, k)
    }
    #[inline(always)]
    pub fn op_multiply_vector2_d_vector2_d(a: Self, b: Self) -> Self {
        Vector2D { x: a.x * b.x, y: a.y * b.y }
    }
    /// The library multiplies by the reciprocal, which can differ in the last bit.
    #[inline(always)]
    pub fn op_division_vector2_d_f64(a: Self, k: f64) -> Self {
        Self::op_multiply_vector2_d_f64(a, 1.0 / k)
    }
    #[inline(always)]
    pub fn op_division_vector2_d_vector2_d(a: Self, b: Self) -> Self {
        Vector2D { x: a.x / b.x, y: a.y / b.y }
    }
    #[inline(always)]
    pub fn distance_squared_vector2_d_vector2_d(a: Self, b: Self) -> f64 {
        let (x, y) = (a.x - b.x, a.y - b.y);
        x * x + y * y
    }
    #[inline(always)]
    pub fn lerp_vector2_d_vector2_d_f64(a: Self, b: Self, k: f64) -> Self {
        Vector2D { x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}
struct_val!(Vector2 { x = "X", y = "Y" });

impl Vector2 {
    #[inline(always)]
    pub fn equals_vector2(self, o: Self) -> bool {
        self == o
    }
    #[inline(always)]
    pub fn op_unary_negation(a: Self) -> Self {
        Vector2 { x: -a.x, y: -a.y }
    }
    #[inline(always)]
    pub fn op_inequality(a: Self, b: Self) -> bool {
        a != b
    }
    pub fn unit_y() -> Self {
        Vector2 { x: 0.0, y: 1.0 }
    }
    #[inline(always)]
    pub fn lerp_vector2_vector2_f32(a: Self, b: Self, k: f32) -> Self {
        Vector2 { x: math_helper::lerp(a.x, b.x, k), y: math_helper::lerp(a.y, b.y, k) }
    }
    #[inline(always)]
    pub fn new_f32_f32(x: f32, y: f32) -> Self {
        Vector2 { x, y }
    }
    pub fn zero() -> Self {
        Vector2 { x: 0.0, y: 0.0 }
    }
    pub fn unit_x() -> Self {
        Vector2 { x: 1.0, y: 0.0 }
    }
    #[inline(always)]
    pub fn op_equality(a: Self, b: Self) -> bool {
        a == b
    }
    pub fn normalize_vector2(a: Self) -> Self {
        let k = 1.0 / ((a.x * a.x + a.y * a.y) as f64).sqrt() as f32;
        Vector2 { x: a.x * k, y: a.y * k }
    }
    #[inline(always)]
    pub fn op_addition(a: Self, b: Self) -> Self {
        Vector2 { x: a.x + b.x, y: a.y + b.y }
    }
    #[inline(always)]
    pub fn op_subtraction(a: Self, b: Self) -> Self {
        Vector2 { x: a.x - b.x, y: a.y - b.y }
    }
    #[inline(always)]
    pub fn length(self) -> f32 {
        ((self.x * self.x + self.y * self.y) as f64).sqrt() as f32
    }
    #[inline(always)]
    pub fn distance_vector2_vector2(a: Self, b: Self) -> f32 {
        Self::op_subtraction(a, b).length()
    }
    #[inline(always)]
    pub fn op_multiply_vector2_f32(a: Self, k: f32) -> Self {
        Vector2 { x: a.x * k, y: a.y * k }
    }
    /// On the game's Mono this equals the true division (measured: plan 72, 10b-10a2).
    #[inline(always)]
    pub fn op_division_vector2_f32(a: Self, d: f32) -> Self {
        Vector2 { x: a.x / d, y: a.y / d }
    }
    #[inline(always)]
    pub fn op_multiply_f32_vector2(k: f32, a: Self) -> Self {
        Self::op_multiply_vector2_f32(a, k)
    }
    pub fn one() -> Self {
        Vector2 { x: 1.0, y: 1.0 }
    }
    pub fn new_f32(k: f32) -> Self {
        Vector2 { x: k, y: k }
    }
    /// `v.Normalize()` changes `v`.
    pub fn normalize(&mut self) {
        *self = Self::normalize_vector2(*self);
    }
    pub fn length_squared(self) -> f32 {
        self.x * self.x + self.y * self.y
    }
    pub fn distance_squared_vector2_vector2(a: Self, b: Self) -> f32 {
        Self::op_subtraction(a, b).length_squared()
    }
    pub fn dot_vector2_vector2(a: Self, b: Self) -> f32 {
        a.x * b.x + a.y * b.y
    }
    pub fn reflect_vector2_vector2(v: Self, normal: Self) -> Self {
        let k = 2.0 * Self::dot_vector2_vector2(v, normal);
        Vector2 { x: v.x - k * normal.x, y: v.y - k * normal.y }
    }
    pub fn smooth_step_vector2_vector2_f32(a: Self, b: Self, k: f32) -> Self {
        Vector2 { x: math_helper::smooth_step(a.x, b.x, k), y: math_helper::smooth_step(a.y, b.y, k) }
    }
    #[inline(always)]
    pub fn op_division_vector2_vector2(a: Self, b: Self) -> Self {
        Vector2 { x: a.x / b.x, y: a.y / b.y }
    }
    pub fn clamp_vector2_vector2_vector2(a: Self, min: Self, max: Self) -> Self {
        Vector2 { x: math_helper::clamp(a.x, min.x, max.x), y: math_helper::clamp(a.y, min.y, max.y) }
    }
    pub fn catmull_rom_vector2_vector2_vector2_vector2_f32(a: Self, b: Self, c: Self, d: Self, k: f32) -> Self {
        Vector2 { x: math_helper::catmull_rom(a.x, b.x, c.x, d.x, k), y: math_helper::catmull_rom(a.y, b.y, c.y, d.y, k) }
    }
    pub fn hermite_vector2_vector2_vector2_vector2_f32(a: Self, ta: Self, b: Self, tb: Self, k: f32) -> Self {
        Vector2 { x: math_helper::hermite(a.x, ta.x, b.x, tb.x, k), y: math_helper::hermite(a.y, ta.y, b.y, tb.y, k) }
    }
    pub fn op_multiply_vector2_vector2(a: Self, b: Self) -> Self {
        Vector2 { x: a.x * b.x, y: a.y * b.y }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}
struct_val!(Point { x = "X", y = "Y" });

impl Point {
    #[inline(always)]
    pub fn op_inequality(a: Self, b: Self) -> bool {
        a != b
    }
    #[inline(always)]
    pub fn new(x: i32, y: i32) -> Self {
        Point { x, y }
    }
    pub fn zero() -> Self {
        Point { x: 0, y: 0 }
    }
    #[inline(always)]
    pub fn op_equality(a: Self, b: Self) -> bool {
        a == b
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Rectangle {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}
struct_val!(Rectangle { x = "X", y = "Y", width = "Width", height = "Height" });

impl Rectangle {
    pub fn intersect_rectangle_rectangle(a: Self, b: Self) -> Self {
        if !a.intersects_rectangle(b) {
            return Self::empty();
        }
        let (x, y) = (a.x.max(b.x), a.y.max(b.y));
        Rectangle::new(x, y, a.right().min(b.right()) - x, a.bottom().min(b.bottom()) - y)
    }
    pub fn set_location(&mut self, p: Point) {
        (self.x, self.y) = (p.x, p.y);
    }
    /// `Rectangle.Union(ref a, ref b, out a)`: FNA writes the corner before it reads the far sides, so they are measured from the new corner.
    pub fn union_into_first(a: Self, b: Self) -> Self {
        let a = Rectangle::new(a.x.min(b.x), a.y.min(b.y), a.width, a.height);
        Rectangle::new(a.x, a.y, a.right().max(b.right()) - a.x, a.bottom().max(b.bottom()) - a.y)
    }
    pub fn union_rectangle_rectangle(a: Self, b: Self) -> Self {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Rectangle::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
    }
    pub fn op_inequality(a: Self, b: Self) -> bool {
        a != b
    }
    pub fn empty() -> Self {
        Rectangle::default()
    }
    #[inline(always)]
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Rectangle { x, y, width, height }
    }
    pub fn center(self) -> Point {
        Point { x: self.x + self.width / 2, y: self.y + self.height / 2 }
    }
    pub fn contains_point(self, p: Point) -> bool {
        self.contains_i32_i32(p.x, p.y)
    }
    pub fn inflate(&mut self, x: i32, y: i32) {
        self.x -= x;
        self.y -= y;
        self.width += x * 2;
        self.height += y * 2;
    }
    /// `r.Offset(x, y)` changes `r`.
    pub fn offset_i32_i32(&mut self, x: i32, y: i32) {
        self.x = self.x.wrapping_add(x);
        self.y = self.y.wrapping_add(y);
    }
    pub fn offset_point(&mut self, p: Point) {
        self.offset_i32_i32(p.x, p.y);
    }
    pub fn intersects_rectangle(self, o: Rectangle) -> bool {
        o.x < self.x.wrapping_add(self.width) && self.x < o.x.wrapping_add(o.width) && o.y < self.y.wrapping_add(self.height) && self.y < o.y.wrapping_add(o.height)
    }
    pub fn left(self) -> i32 {
        self.x
    }
    pub fn right(self) -> i32 {
        self.x.wrapping_add(self.width)
    }
    pub fn top(self) -> i32 {
        self.y
    }
    pub fn bottom(self) -> i32 {
        self.y.wrapping_add(self.height)
    }
    #[inline(always)]
    pub fn contains_i32_i32(self, x: i32, y: i32) -> bool {
        self.x <= x && x < self.x.wrapping_add(self.width) && self.y <= y && y < self.y.wrapping_add(self.height)
    }
}

pub mod math {
    #[inline(always)]
    pub fn abs_f64(x: f64) -> f64 {
        x.abs()
    }
    /// `Math.Max` and `Math.Min` for integers.
    #[inline(always)]
    pub fn max_i32(a: i32, b: i32) -> i32 {
        a.max(b)
    }
    #[inline(always)]
    pub fn min_u16(a: u16, b: u16) -> u16 {
        a.min(b)
    }
    #[inline(always)]
    pub fn max_u16(a: u16, b: u16) -> u16 {
        a.max(b)
    }
    #[inline(always)]
    pub fn min_i32(a: i32, b: i32) -> i32 {
        a.min(b)
    }
    /// `Math.Max` and `Math.Min` for doubles: NaN wins.
    #[inline(always)]
    pub fn max_f64(a: f64, b: f64) -> f64 {
        if a > b || a.is_nan() { a } else { b }
    }
    #[inline(always)]
    pub fn max_f32(a: f32, b: f32) -> f32 {
        if a > b || a.is_nan() { a } else { b }
    }
    #[inline(always)]
    pub fn min_f32(a: f32, b: f32) -> f32 {
        if a < b || a.is_nan() { a } else { b }
    }
    #[inline(always)]
    pub fn sign_f32(x: f32) -> i32 {
        sign_f64(x as f64)
    }
    pub fn floor(x: f64) -> f64 {
        x.floor()
    }
    /// `Math.Round(x, digits)`.
    pub fn round_2(x: f64, digits: i32) -> f64 {
        if x.abs() >= 1e16 {
            return x;
        }
        let k = 10f64.powi(digits);
        round(x * k) / k
    }
    /// `Math.Log`.
    pub fn log(x: f64) -> f64 {
        x.ln()
    }
    pub fn ieee_remainder(x: f64, y: f64) -> f64 {
        x - y * (x / y).round_ties_even()
    }
    #[inline(always)]
    pub fn sign_f64(x: f64) -> i32 {
        if x.is_nan() {
            crate::rt::throw("ArithmeticException: Math.Sign(NaN)")
        }
        (x > 0.0) as i32 - (x < 0.0) as i32
    }
    #[inline(always)]
    pub fn min_f64(a: f64, b: f64) -> f64 {
        if a < b || a.is_nan() { a } else { b }
    }
    /// `Math.Round`: halves go to the even number.
    #[inline(always)]
    pub fn round(x: f64) -> f64 {
        x.round_ties_even()
    }
    #[inline(always)]
    pub fn sign_i32(x: i32) -> i32 {
        x.signum()
    }
    #[inline(always)]
    pub fn pow(x: f64, y: f64) -> f64 {
        x.powf(y)
    }
    #[inline(always)]
    pub fn ceiling(x: f64) -> f64 {
        x.ceil()
    }
    /// One step of `Utils.Max`: `b` when it is greater than `a`.
    #[inline(always)]
    pub fn greater<T: PartialOrd>(a: T, b: T) -> T {
        if b > a { b } else { a }
    }
    /// `Utils.Clamp`: the upper bound is looked at first. (With NaN, `CompareTo` would put it below everything; nothing here clamps one.)
    #[inline(always)]
    pub fn clamp<T: PartialOrd>(v: T, min: T, max: T) -> T {
        if v > max {
            max
        } else if v < min {
            min
        } else {
            v
        }
    }
    #[inline(always)]
    pub fn sqrt(x: f64) -> f64 {
        x.sqrt()
    }
    #[inline(always)]
    pub fn abs_f32(x: f32) -> f32 {
        x.abs()
    }
    #[inline(always)]
    pub fn atan2(y: f64, x: f64) -> f64 {
        y.atan2(x)
    }
    #[inline(always)]
    pub fn sin(x: f64) -> f64 {
        x.sin()
    }
    #[inline(always)]
    pub fn cos(x: f64) -> f64 {
        x.cos()
    }
    #[inline(always)]
    pub fn abs_i32(x: i32) -> i32 {
        x.checked_abs().unwrap_or_else(|| crate::rt::throw("OverflowException: Math.Abs(int.MinValue)"))
    }
}

/// XNA's `MathHelper`.
pub mod math_helper {
    /// FNA's `MathHelper.CatmullRom`.
    pub fn catmull_rom(v1: f32, v2: f32, v3: f32, v4: f32, amount: f32) -> f32 {
        // The square in single precision, the cube in double.
        let sq = (amount * amount) as f64;
        let cubed = sq * amount as f64;
        let (a, b, c, d) = (v1 as f64, v2 as f64, v3 as f64, v4 as f64);
        (0.5 * (2.0 * b + ((v3 - v1) * amount) as f64 + (2.0 * a - 5.0 * b + 4.0 * c - d) * sq + (3.0 * b - a - 3.0 * c + d) * cubed)) as f32
    }
    /// FNA halves 1 until adding it to 1 changes nothing: 2^-24.
    fn within_epsilon(a: f32, b: f32) -> bool {
        (a - b).abs() < 5.9604645e-8
    }
    /// FNA's `MathHelper.Hermite`.
    pub fn hermite(v1: f32, t1: f32, v2: f32, t2: f32, amount: f32) -> f32 {
        if within_epsilon(amount, 0.0) || within_epsilon(amount, 1.0) {
            return if within_epsilon(amount, 0.0) { v1 } else { v2 };
        }
        let (a, ta, b, tb, s) = (v1 as f64, t1 as f64, v2 as f64, t2 as f64, amount as f64);
        ((2.0 * a - 2.0 * b + tb + ta) * (s * s * s) + (3.0 * b - 3.0 * a - 2.0 * ta - tb) * (s * s) + ta * s + a) as f32
    }
    pub fn min(a: f32, b: f32) -> f32 {
        if a < b { a } else { b }
    }
    pub fn to_degrees(r: f32) -> f32 {
        (r as f64 * 57.295779513082320876798154814105) as f32
    }
    pub fn to_radians(d: f32) -> f32 {
        (d as f64 * 0.017453292519943295769236907684886) as f32
    }
    /// As the native modules have it (npc/ai_078.rs).
    pub fn wrap_angle(angle: f32) -> f32 {
        let a = angle % std::f32::consts::TAU;
        if a <= -std::f32::consts::PI {
            a + std::f32::consts::TAU
        } else if a > std::f32::consts::PI {
            a - std::f32::consts::TAU
        } else {
            a
        }
    }
    /// As the native modules have it (npc/ai_078.rs).
    pub fn smooth_step(v1: f32, v2: f32, amount: f32) -> f32 {
        let amount = clamp(amount, 0.0, 1.0);
        if within_epsilon(amount, 0.0) || within_epsilon(amount, 1.0) {
            return if within_epsilon(amount, 0.0) { v1 } else { v2 };
        }
        let (a, b, s) = (v1 as f64, v2 as f64, amount as f64);
        ((2.0 * a - 2.0 * b) * (s * s * s) + (3.0 * b - 3.0 * a) * (s * s) + a) as f32
    }
    #[inline(always)]
    pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
        a + (b - a) * k
    }
    #[inline(always)]
    pub fn max(a: f32, b: f32) -> f32 {
        if a > b { a } else { b }
    }
    #[inline(always)]
    pub fn clamp(v: f32, min: f32, max: f32) -> f32 {
        let v = if v > max { max } else { v };
        if v < min { min } else { v }
    }
}

/// `Microsoft.Xna.Framework.Vector4`: a place and a speed together.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Vector4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}
struct_val!(Vector4 { x = "X", y = "Y", z = "Z", w = "W" });

impl Vector4 {
    pub fn op_inequality(a: Self, b: Self) -> bool {
        a != b
    }
    pub fn new_vector2_f32_f32(v: Vector2, z: f32, w: f32) -> Self {
        Vector4 { x: v.x, y: v.y, z, w }
    }
}

/// `Vector3`, `Color` and `TimeSpan`: only the running game's state has them.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
struct_val!(Vector3 { x = "X", y = "Y", z = "Z" });
impl Vector3 {
    pub fn op_division_vector3_f32(a: Self, k: f32) -> Self {
        let f = 1.0 / k;
        Vector3 { x: a.x * f, y: a.y * f, z: a.z * f }
    }
    pub fn op_multiply_vector3_f32(a: Self, k: f32) -> Self {
        Vector3 { x: a.x * k, y: a.y * k, z: a.z * k }
    }
    pub fn op_addition(a: Self, b: Self) -> Self {
        Vector3 { x: a.x + b.x, y: a.y + b.y, z: a.z + b.z }
    }
    pub fn op_inequality(a: Self, b: Self) -> bool {
        a != b
    }
    pub fn lerp_vector3_vector3_f32(a: Self, b: Self, k: f32) -> Self {
        Vector3 { x: math_helper::lerp(a.x, b.x, k), y: math_helper::lerp(a.y, b.y, k), z: math_helper::lerp(a.z, b.z, k) }
    }
    pub fn length(self) -> f32 {
        ((self.x * self.x + self.y * self.y + self.z * self.z) as f64).sqrt() as f32
    }
    pub fn new_f32_f32_f32(x: f32, y: f32, z: f32) -> Self {
        Vector3 { x, y, z }
    }
    pub fn one() -> Self {
        Vector3 { x: 1.0, y: 1.0, z: 1.0 }
    }
    pub fn zero() -> Self {
        Self::default()
    }
}

/// `Matrix.CreateRotationZ`: the only matrix the game's rules use.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Turn(pub f32);

impl Turn {
    /// `Vector2.Transform(position, matrix)`.
    pub fn turn(self, v: Vector2) -> Vector2 {
        let (cos, sin) = ((self.0 as f64).cos() as f32, (self.0 as f64).sin() as f32);
        Vector2 { x: v.x * cos + v.y * -sin, y: v.x * sin + v.y * cos }
    }
}

/// Red in the lowest byte, as XNA packs it.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub packed: u32,
}
struct_val!(Color { packed = "packedValue" });

impl Color {
    /// `new Color(Vector3)`.
    pub fn new_vector3(v: Vector3) -> Self {
        let part = |x: f32| math_helper::clamp(x * 255.0, 0.0, 255.0) as u8 as i32;
        Self::new_i32_i32_i32(part(v.x), part(v.y), part(v.z))
    }
    pub fn new_i32_i32_i32_i32(r: i32, g: i32, b: i32, a: i32) -> Self {
        let c = |v: i32| v.clamp(0, 255) as u8;
        Color { packed: u32::from_le_bytes([c(r), c(g), c(b), c(a)]) }
    }
    pub fn new_i32_i32_i32(r: i32, g: i32, b: i32) -> Self {
        Self::new_i32_i32_i32_i32(r, g, b, 255)
    }
    fn part(self, k: usize) -> u8 {
        self.packed.to_le_bytes()[k]
    }
    fn set_part(&mut self, k: usize, v: u8) {
        let mut p = self.packed.to_le_bytes();
        p[k] = v;
        self.packed = u32::from_le_bytes(p);
    }
    pub fn r(self) -> u8 {
        self.part(0)
    }
    pub fn g(self) -> u8 {
        self.part(1)
    }
    pub fn b(self) -> u8 {
        self.part(2)
    }
    pub fn a(self) -> u8 {
        self.part(3)
    }
    pub fn set_r(&mut self, v: u8) {
        self.set_part(0, v)
    }
    pub fn set_g(&mut self, v: u8) {
        self.set_part(1, v)
    }
    pub fn set_b(&mut self, v: u8) {
        self.set_part(2, v)
    }
    pub fn set_a(&mut self, v: u8) {
        self.set_part(3, v)
    }
    /// Parts from 0 to 1.
    pub fn new_f32_f32_f32_f32(r: f32, g: f32, b: f32, a: f32) -> Self {
        let c = |v: f32| math_helper::clamp(v * 255.0, 0.0, 255.0) as i32;
        Self::new_i32_i32_i32_i32(c(r), c(g), c(b), c(a))
    }
    pub fn new_f32_f32_f32(r: f32, g: f32, b: f32) -> Self {
        Self::new_f32_f32_f32_f32(r, g, b, 1.0)
    }
    pub fn op_multiply(c: Self, k: f32) -> Self {
        let m = |v: u8| math_helper::clamp(v as f32 * k, 0.0, 255.0) as i32;
        Self::new_i32_i32_i32_i32(m(c.r()), m(c.g()), m(c.b()), m(c.a()))
    }
    pub fn g_(self) -> u8 {
        self.g()
    }
    pub fn blue() -> Self {
        Self::new_i32_i32_i32(0, 0, 255)
    }
    pub fn crimson() -> Self {
        Self::new_i32_i32_i32(220, 20, 60)
    }
    pub fn dark_orange() -> Self {
        Self::new_i32_i32_i32(255, 140, 0)
    }
    pub fn ghost_white() -> Self {
        Self::new_i32_i32_i32(248, 248, 255)
    }
    pub fn gold() -> Self {
        Self::new_i32_i32_i32(255, 215, 0)
    }
    pub fn indigo() -> Self {
        Self::new_i32_i32_i32(75, 0, 130)
    }
    pub fn light_blue() -> Self {
        Self::new_i32_i32_i32(173, 216, 230)
    }
    pub fn light_pink() -> Self {
        Self::new_i32_i32_i32(255, 182, 193)
    }
    pub fn light_sea_green() -> Self {
        Self::new_i32_i32_i32(32, 178, 170)
    }
    pub fn orange() -> Self {
        Self::new_i32_i32_i32(255, 165, 0)
    }
    pub fn purple() -> Self {
        Self::new_i32_i32_i32(128, 0, 128)
    }
    pub fn red() -> Self {
        Self::new_i32_i32_i32(255, 0, 0)
    }
    pub fn royal_blue() -> Self {
        Self::new_i32_i32_i32(65, 105, 225)
    }
    pub fn sky_blue() -> Self {
        Self::new_i32_i32_i32(135, 206, 235)
    }
    pub fn to_vector3(self) -> Vector3 {
        Vector3 { x: self.r() as f32 / 255.0, y: self.g() as f32 / 255.0, z: self.b() as f32 / 255.0 }
    }
    pub fn set_packed_value(&mut self, v: u32) {
        self.packed = v;
    }
    pub fn packed(self) -> u32 {
        self.packed
    }
    pub fn yellow() -> Self {
        Self::new_i32_i32_i32(255, 255, 0)
    }
    pub fn pink() -> Self {
        Self::new_i32_i32_i32(255, 192, 203)
    }
    pub fn green() -> Self {
        Self::new_i32_i32_i32(0, 128, 0)
    }
    pub fn white() -> Self {
        Self::new_i32_i32_i32(255, 255, 255)
    }
    pub fn transparent() -> Self {
        Self::default()
    }
    pub fn black() -> Self {
        Self::new_i32_i32_i32(0, 0, 0)
    }
    pub fn cyan() -> Self {
        Self::new_i32_i32_i32(0, 255, 255)
    }
    pub fn op_inequality(a: Self, b: Self) -> bool {
        a != b
    }
    pub fn hot_pink() -> Self {
        Self::new_i32_i32_i32(255, 105, 180)
    }
    pub fn lime_green() -> Self {
        Self::new_i32_i32_i32(50, 205, 50)
    }
    pub fn cornflower_blue() -> Self {
        Self::new_i32_i32_i32(100, 149, 237)
    }
    pub fn lerp(a: Self, b: Self, k: f32) -> Self {
        let k = math_helper::clamp(k, 0.0, 1.0);
        let m = |a: u8, b: u8| math_helper::lerp(a as f32, b as f32, k) as i32;
        Self::new_i32_i32_i32_i32(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
    }
}

/// In ticks of 100 ns.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct TimeSpan {
    pub ticks: i64,
}
struct_val!(TimeSpan { ticks = "_ticks" });

/// `System.DateTime`: ticks of 100 ns since the year 1, the kind of time in the two highest bits.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub struct DateTime {
    pub data: u64,
}
struct_val!(DateTime { data = "_dateData" });

/// A `HashSet<Vector2>`: C# compares the numbers, for which -0 is 0.
impl Eq for Vector2 {}
impl std::hash::Hash for Vector2 {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        ((self.x + 0.0).to_bits(), (self.y + 0.0).to_bits()).hash(h)
    }
}
