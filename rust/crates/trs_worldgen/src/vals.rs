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
    pub fn op_addition(a: Self, b: Self) -> Self {
        Vector2D { x: a.x + b.x, y: a.y + b.y }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}
struct_val!(Vector2 { x = "X", y = "Y" });

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}
struct_val!(Point { x = "X", y = "Y" });

impl Point {
    #[inline(always)]
    pub fn new(x: i32, y: i32) -> Self {
        Point { x, y }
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
    #[inline(always)]
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Rectangle { x, y, width, height }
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
    #[inline(always)]
    pub fn sqrt(x: f64) -> f64 {
        x.sqrt()
    }
    #[inline(always)]
    pub fn abs_i32(x: i32) -> i32 {
        x.checked_abs().expect("OverflowException: Math.Abs(int.MinValue)")
    }
}
