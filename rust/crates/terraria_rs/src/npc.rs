//! The command record the entries of `player` build, and the line of sight between two boxes.

pub(crate) const NPC_CMD_DONE: u16 = 0;

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcCommand {
    pub kind: u16,
    pub reserved: u16,
    pub ints: [i32; 8],
    pub floats: [f32; 8],
}

impl NpcCommand {
    pub(crate) fn new(kind: u16) -> Self {
        Self { kind, ..Self::default() }
    }
}

/// `Collision.CanHit(Vector2, w, h, Vector2, w, h)`: `Vector2.ToPoint()` truncates, then the integer overload.
pub fn can_hit_points(x1: f32, y1: f32, w1: i32, h1: i32, x2: f32, y2: f32, w2: i32, h2: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_can_hit(x1 as i32, y1 as i32, w1, h1, x2 as i32, y2 as i32, w2, h2)
}
