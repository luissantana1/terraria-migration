//! Vanilla's `StyleDimension`, `Alignment`, `CalculatedStyle` and `SnapPoint` (Terraria/UI/), ported 1:1 (plan 70, 8b2 slice 2).
//! Float operations keep vanilla's order, so the layout is bit for bit the C# one (the layout check, `tests/layout.rs`).

/// `StyleDimension`: a size or position as pixels plus a percentage of the container's size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StyleDimension {
    pub pixels: f32,
    pub percent: f32,
}

impl StyleDimension {
    /// `StyleDimension.Fill`: 0 pixels and 100 percent.
    pub const FILL: StyleDimension = StyleDimension { pixels: 0.0, percent: 1.0 };
    /// `StyleDimension.Empty`.
    pub const EMPTY: StyleDimension = StyleDimension { pixels: 0.0, percent: 0.0 };

    pub const fn new(pixels: f32, percent: f32) -> Self {
        StyleDimension { pixels, percent }
    }

    pub fn from_pixels(pixels: f32) -> Self {
        StyleDimension { pixels, percent: 0.0 }
    }

    pub fn from_percent(percent: f32) -> Self {
        StyleDimension { pixels: 0.0, percent }
    }

    /// `Pixels + Precent * containerSize`.
    pub fn get_value(self, container_size: f32) -> f32 {
        self.pixels + self.percent * container_size
    }
}

/// XNA's `MathHelper.Clamp(float, float, float)`: the maximum is applied first, then the minimum.
pub fn clamp(value: f32, min: f32, max: f32) -> f32 {
    let value = if value > max { max } else { value };
    if value < min {
        min
    } else {
        value
    }
}

/// `Alignment`: the offset multipliers of an element inside its parent (0 = start, 0.5 = middle, 1 = end).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alignment {
    pub horizontal: f32,
    pub vertical: f32,
}

impl Alignment {
    pub const TOP_LEFT: Alignment = Alignment { horizontal: 0.0, vertical: 0.0 };
    pub const TOP: Alignment = Alignment { horizontal: 0.5, vertical: 0.0 };
    pub const TOP_RIGHT: Alignment = Alignment { horizontal: 1.0, vertical: 0.0 };
    pub const LEFT: Alignment = Alignment { horizontal: 0.0, vertical: 0.5 };
    pub const CENTER: Alignment = Alignment { horizontal: 0.5, vertical: 0.5 };
    pub const RIGHT: Alignment = Alignment { horizontal: 1.0, vertical: 0.5 };
    pub const BOTTOM_LEFT: Alignment = Alignment { horizontal: 0.0, vertical: 1.0 };
    pub const BOTTOM: Alignment = Alignment { horizontal: 0.5, vertical: 1.0 };
    pub const BOTTOM_RIGHT: Alignment = Alignment { horizontal: 1.0, vertical: 1.0 };
}

/// `CalculatedStyle`: a rectangle in UI pixels (float, as vanilla keeps it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CalculatedStyle {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// `Rectangle` (XNA): integer position and size, as `CalculatedStyle.ToRectangle` truncates to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl CalculatedStyle {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        CalculatedStyle { x, y, width, height }
    }

    /// `(int)X`, `(int)Y`, `(int)Width`, `(int)Height`: truncation toward zero, as the C# casts do.
    pub fn to_rectangle(self) -> Rect {
        Rect { x: self.x as i32, y: self.y as i32, width: self.width as i32, height: self.height as i32 }
    }

    /// `Position()`: the top-left corner.
    pub fn position(self) -> [f32; 2] {
        [self.x, self.y]
    }

    /// `Center()`: `X + Width * 0.5` and `Y + Height * 0.5`.
    pub fn center(self) -> [f32; 2] {
        [self.x + self.width * 0.5, self.y + self.height * 0.5]
    }
}

impl Rect {
    /// `Rectangle.Contains(Point)`: the left and top edges are inside, the right and bottom edges are not.
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// `SnapPoint`: a named point on an element, at an anchor (a fraction of its size) plus an offset in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct SnapPoint {
    pub name: String,
    pub id: i32,
    anchor: [f32; 2],
    offset: [f32; 2],
    /// Set by `calculate`.
    pub position: [f32; 2],
}

impl SnapPoint {
    pub fn new(name: &str, id: i32, anchor: [f32; 2], offset: [f32; 2]) -> Self {
        SnapPoint { name: name.to_string(), id, anchor, offset, position: [0.0, 0.0] }
    }

    /// `Position = dimensions.Position() + _offset + _anchor * (Width, Height)`, component by component, in that order.
    pub fn calculate(&mut self, dimensions: CalculatedStyle) {
        let p = dimensions.position();
        self.position = [
            (p[0] + self.offset[0]) + self.anchor[0] * dimensions.width,
            (p[1] + self.offset[1]) + self.anchor[1] * dimensions.height,
        ];
    }

    /// `ThisIsAHackThatChangesTheSnapPointsInfo`: vanilla's own method, kept for the same callers.
    pub fn change_info(&mut self, anchor: [f32; 2], offset: [f32; 2], id: i32) {
        self.anchor = anchor;
        self.offset = offset;
        self.id = id;
    }
}
