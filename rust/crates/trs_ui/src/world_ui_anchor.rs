//! `GameContent/UI/WorldUIAnchor.cs` (74) (plan 70, 8g9c): where a world-space UI thing is pinned (an entity, a tile box or a
//! point), and whether a target point is within a tile range of it (`InRange`).
//!
//! Vanilla's `Entity` anchor holds a live reference. The port holds the entity's box (`EntityBox`: the centre, width and
//! height) as the caller read it from the snapshot this frame, so the caller refreshes it each frame. A `Tile` anchor is the
//! centre of a tile box, in pixels (16 per tile), with its size in pixels. The port's emote anchor (`trs_present::emote::Anchor`)
//! is the same kind of value for the bubbles; the two are not yet joined (see the status in plan 70).
//!
//! No snapshot, input, CALL, command-kind or ABI change.

use trs_present::dust::Vec2;

/// `AnchorType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorType {
    Entity,
    Tile,
    Pos,
    None,
}

/// The box of an entity anchor: `Entity.Center` (pixels), `width` and `height` (pixels, ints in vanilla).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntityBox {
    pub center: Vec2,
    pub width: i32,
    pub height: i32,
}

/// `WorldUIAnchor`. `Default` is `new WorldUIAnchor()`: type `None`, zero position and size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldUiAnchor {
    pub kind: AnchorType,
    pub entity: Option<EntityBox>,
    pub pos: Vec2,
    pub size: Vec2,
}

impl Default for WorldUiAnchor {
    fn default() -> Self {
        WorldUiAnchor::none()
    }
}

impl WorldUiAnchor {
    /// `WorldUIAnchor()`.
    pub fn none() -> Self {
        WorldUiAnchor { kind: AnchorType::None, entity: None, pos: Vec2::ZERO, size: Vec2::ZERO }
    }

    /// `WorldUIAnchor(Entity anchor)`, with the entity's box as read this frame.
    pub fn entity(entity: EntityBox) -> Self {
        WorldUiAnchor { kind: AnchorType::Entity, entity: Some(entity), pos: Vec2::ZERO, size: Vec2::ZERO }
    }

    /// `WorldUIAnchor(Vector2 anchor)`: a point.
    pub fn point(pos: Vec2) -> Self {
        WorldUiAnchor { kind: AnchorType::Pos, entity: None, pos, size: Vec2::ZERO }
    }

    /// `WorldUIAnchor(int topLeftX, int topLeftY, int width, int height)`: the centre of the tile box, times 16, and its size times 16.
    pub fn tile(top_left_x: i32, top_left_y: i32, width: i32, height: i32) -> Self {
        let pos = Vec2::new(top_left_x as f32 + width as f32 / 2.0, top_left_y as f32 + height as f32 / 2.0) * 16.0;
        let size = Vec2::new(width as f32, height as f32) * 16.0;
        WorldUiAnchor { kind: AnchorType::Tile, entity: None, pos, size }
    }

    /// `InRange(target, tileRangeX, tileRangeY)`. The range is in tiles; the bounds are inclusive. An anchor of type `None`
    /// is always in range. An entity anchor with no box (the caller gave none) is out of range.
    pub fn in_range(&self, target: Vec2, tile_range_x: f32, tile_range_y: f32) -> bool {
        match self.kind {
            AnchorType::Entity => {
                let Some(e) = self.entity else { return false };
                if (target.x - e.center.x).abs() <= tile_range_x * 16.0 + e.width as f32 / 2.0 {
                    (target.y - e.center.y).abs() <= tile_range_y * 16.0 + e.height as f32 / 2.0
                } else {
                    false
                }
            }
            AnchorType::Pos => {
                if (target.x - self.pos.x).abs() <= tile_range_x * 16.0 {
                    (target.y - self.pos.y).abs() <= tile_range_y * 16.0
                } else {
                    false
                }
            }
            AnchorType::Tile => {
                if (target.x - self.pos.x).abs() <= tile_range_x * 16.0 + self.size.x / 2.0 {
                    (target.y - self.pos.y).abs() <= tile_range_y * 16.0 + self.size.y / 2.0
                } else {
                    false
                }
            }
            AnchorType::None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_anchor_is_the_centre_of_its_box_in_pixels() {
        // (380, 270) 2 by 2: the centre is (381, 271) tiles, 16 px each, and the size is 32 by 32 px.
        let a = WorldUiAnchor::tile(380, 270, 2, 2);
        assert_eq!(a.pos, Vec2::new(6096.0, 4336.0));
        assert_eq!(a.size, Vec2::new(32.0, 32.0));
        assert_eq!(a.kind, AnchorType::Tile);
    }

    #[test]
    fn a_tile_anchor_range_is_inclusive_and_adds_half_the_size() {
        let a = WorldUiAnchor::tile(380, 270, 2, 2);
        // In x: 1 tile of range plus half of 32 px = 32 px. The bound is inclusive.
        assert!(a.in_range(Vec2::new(6096.0 + 32.0, 4336.0), 1.0, 1.0));
        assert!(!a.in_range(Vec2::new(6096.0 + 33.0, 4336.0), 1.0, 1.0));
        assert!(a.in_range(Vec2::new(6096.0, 4336.0 + 32.0), 1.0, 1.0));
        assert!(!a.in_range(Vec2::new(6096.0, 4336.0 + 33.0), 1.0, 1.0));
    }

    #[test]
    fn an_entity_anchor_adds_half_its_box() {
        let e = EntityBox { center: Vec2::new(100.0, 100.0), width: 20, height: 40 };
        let a = WorldUiAnchor::entity(e);
        // x: 2 tiles (32 px) plus half of 20 (10) = 42 px.
        assert!(a.in_range(Vec2::new(142.0, 100.0), 2.0, 1.0));
        assert!(!a.in_range(Vec2::new(143.0, 100.0), 2.0, 1.0));
        // y: 1 tile (16) plus half of 40 (20) = 36 px.
        assert!(a.in_range(Vec2::new(100.0, 136.0), 2.0, 1.0));
        assert!(!a.in_range(Vec2::new(100.0, 137.0), 2.0, 1.0));
    }

    #[test]
    fn a_point_anchor_has_no_half_size_and_none_is_always_in_range() {
        let p = WorldUiAnchor::point(Vec2::new(50.0, 50.0));
        assert!(p.in_range(Vec2::new(66.0, 50.0), 1.0, 1.0));
        assert!(!p.in_range(Vec2::new(67.0, 50.0), 1.0, 1.0));
        assert!(WorldUiAnchor::none().in_range(Vec2::new(1e6, -1e6), 0.0, 0.0));
        assert_eq!(WorldUiAnchor::default().kind, AnchorType::None);
    }
}
