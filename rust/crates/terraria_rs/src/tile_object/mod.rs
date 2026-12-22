//! `TileObject.CanPlace`, `TileObject.Place` (pristine `TileObject.cs` 29-858) and `WorldGen.IsTileReplaceable` (pristine `WorldGen.cs` 62945-62993),
//! plan 72 10b-9d: the placing checks and the multi-tile write for objects (chairs, tables, beds, doors, banners, torches, paintings, ...), ported
//! statement for statement with every `Main.rand` draw in vanilla's order.
//!
//! `TileObjectData` is a large managed static table (and has mod-added rows), so it is **read through the host**, not copied: one operation
//! (`DATA`) loads the fields of `GetTileData(type, style, alternate)` that these methods read into a snapshot (`Data`), and the few methods of the data
//! class (`LiquidPlace`, `isValidTileAnchor`, `isValidWallAnchor`, `isValidAlternateAnchor`, `CalculatePlacementStyle`, the placement hooks) are one
//! operation each. The table therefore stays in step with pristine (and with mods) by construction. Tile reads and writes go through the same managed
//! `Tile` setters as 9c (`Framing.GetTileSafely` semantics: a null tile is created, a tile outside the world is a fresh temporary one). The preview
//! data (`TileObjectPreviewData`, client UI state) is mutated by host operations in the same order as vanilla.
#![allow(unused_variables, unused_assignments, unused_mut, unused_parens, unused_labels, clippy::all)]

pub mod can_place;
pub mod ffi;
pub mod place;
pub mod replaceable;

pub use crate::tile_place::PlaceEnv;

/// Host operations (the first argument of `PlaceEnv::call`). Operations 1-17 are the 9c tile operations (`tile_place::op`); these are new.
pub mod op {
    pub use crate::tile_place::op::*;
    /// `TileObjectData.GetTileData(type, style, alt)`: [type, style, alt] -> 0 if null, else 1 and the snapshot is readable with `OUT` (see `Data::load`).
    pub const DATA: i32 = 20;
    /// `Framing.GetTileSafely(x, y).<field>`: [x, y, field] (field codes as `TILE_GET`, plus 13 `blockType()` and 14 `topSlope()`).
    pub const TILE_GET_SAFE: i32 = 22;
    /// Setter on `Framing.GetTileSafely(x, y)`: [x, y, field, value] (a tile outside the world is a temporary one, so the write is lost).
    pub const TILE_SET_SAFE: i32 = 23;
    /// `GetTileData(type, style, alt).LiquidPlace(GetTileSafely(x, y))`: [type, style, alt, x, y].
    pub const LIQUID_PLACE: i32 = 24;
    /// `...isValidWallAnchor(wall)`: [type, style, alt, wall].
    pub const VALID_WALL: i32 = 25;
    /// `...isValidTileAnchor(tileType)`: [type, style, alt, tileType].
    pub const VALID_TILE_ANCHOR: i32 = 26;
    /// `...isValidAlternateAnchor(tileType)`: [type, style, alt, tileType].
    pub const VALID_ALT_ANCHOR: i32 = 27;
    /// `...CalculatePlacementStyle(style, alt, random)`: [type, style, alt, random].
    pub const CALC_STYLE: i32 = 28;
    /// `TileObjectData.PlatformFrameWidth()`.
    pub const PLATFORM_FRAME_WIDTH: i32 = 29;
    /// `WorldGen.PlatformProperTopFrame((short)frameX)`: [frameX].
    pub const PLATFORM_PROPER_TOP: i32 = 30;
    /// `HookPlaceOverride.hook(x, y, type, style, 1, alt) == badReturn`: [type, style, alt, x, y].
    pub const PLACE_HOOK: i32 = 31;
    /// `HookCheckIfCanPlace.hook(x, y, type, style, dir, alt) == badReturn && badResponse == 0`: [type, style, alt, x, y, dir].
    pub const CHECK_HOOK: i32 = 32;
    /// `WorldGen.KillTile(x, y)`: [x, y].
    pub const KILL_TILE: i32 = 33;
    /// `NetMessage.SendData(17, -1, -1, null, 0, x, y)`: [x, y].
    pub const SEND_TILE: i32 = 34;
    /// `Main.netMode`.
    pub const NET_MODE: i32 = 35;
    /// `WorldGen.SlopeTile(x, y)`: [x, y].
    pub const SLOPE_TILE: i32 = 36;
    /// `objectPreview.Reset()`.
    pub const PV_RESET: i32 = 40;
    /// `objectPreview.Active = true; Type; Style; Alternate; Size; ObjectStart; Coordinates`: [type, style, alt, w, h, startX, startY, coordX, coordY].
    pub const PV_BEGIN: i32 = 41;
    /// `objectPreview[x, y] = v`: [x, y, v].
    pub const PV_CELL: i32 = 42;
    /// `objectPreview.AllInvalid()`.
    pub const PV_ALL_INVALID: i32 = 43;
    /// `if (placementCache == null) placementCache = new(); placementCache.Reset()`.
    pub const PC_RESET: i32 = 44;
    /// `placementCache.CopyFrom(objectPreview)`.
    pub const PC_COPY_FROM_PV: i32 = 45;
    /// `objectPreview.CopyFrom(placementCache)`.
    pub const PV_COPY_FROM_PC: i32 = 46;
    /// `if (randomCache == null) randomCache = new()`.
    pub const RC_ENSURE: i32 = 47;
    /// `randomCache` field: [k] 0 Type, 1 Coordinates.X, 2 Coordinates.Y, 3 ObjectStart.X, 4 ObjectStart.Y, 5 Random.
    pub const RC_GET: i32 = 48;
    /// `objectPreview.Random = v`: [v].
    pub const PV_SET_RANDOM: i32 = 49;
    /// `randomCache.CopyFrom(objectPreview)`.
    pub const RC_COPY_FROM_PV: i32 = 50;
}

/// Tile field codes shared with `TILE_GET`.
pub mod field {
    pub const TYPE: i32 = 1;
    pub const ACTIVE: i32 = 2;
    pub const NACTIVE: i32 = 3;
    pub const WALL: i32 = 4;
    pub const FRAME_X: i32 = 6;
    pub const FRAME_Y: i32 = 7;
    pub const HALF_BRICK: i32 = 8;
    pub const SLOPE: i32 = 9;
    pub const BLOCK_TYPE: i32 = 13;
    pub const TOP_SLOPE: i32 = 14;
}

/// Content set ids of `op::SET`.
pub mod set {
    pub const TILE_SOLID: i32 = 1;
    pub const TILE_CUT: i32 = 2;
    pub const TILE_SOLID_TOP: i32 = 4;
    pub const BREAKABLE_WHEN_PLACING: i32 = 8;
    pub const NOT_REALLY_SOLID: i32 = 9;
    pub const PLATFORMS: i32 = 11;
    pub const TILE_NO_ATTACH: i32 = 18;
    pub const TILE_TABLE: i32 = 19;
    pub const IS_A_TREE_TRUNK: i32 = 20;
    pub const PREVENTS_TILE_REPLACE_IF_ON_TOP: i32 = 21;
}

/// `AnchorType` flags.
pub mod anchor {
    pub const SOLID_TILE: i32 = 1;
    pub const SOLID_WITH_TOP: i32 = 2;
    pub const TABLE: i32 = 4;
    pub const SOLID_SIDE: i32 = 8;
    pub const TREE: i32 = 0x10;
    pub const ALTERNATE_TILE: i32 = 0x20;
    pub const EMPTY_TILE: i32 = 0x40;
    pub const SOLID_BOTTOM: i32 = 0x80;
    pub const PLATFORM: i32 = 0x100;
    pub const PLANTER_BOX: i32 = 0x200;
    pub const PLATFORM_NON_HAMMERED: i32 = 0x400;
    pub const ALL_FLAT_HEIGHT: i32 = 0x800;
}

/// `AnchorData`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Anchor {
    pub ty: i32,
    pub tile_count: i32,
    pub check_start: i32,
}

/// The fields of a `TileObjectData` that placing reads (a snapshot taken by `op::DATA`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Data {
    pub width: i32,
    pub height: i32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub random_style_range: i32,
    pub alternates_count: i32,
    /// `TileObjectDirection`: 0 None, 1 PlaceLeft, 2 PlaceRight.
    pub direction: i32,
    pub anchor_top: Anchor,
    pub anchor_bottom: Anchor,
    pub anchor_left: Anchor,
    pub anchor_right: Anchor,
    pub anchor_wall: bool,
    pub flatten_anchors: bool,
    pub style_wrap_limit: i32,
    pub style_line_skip: i32,
    pub style_horizontal: bool,
    pub coordinate_full_width: i32,
    pub coordinate_full_height: i32,
    pub coordinate_width: i32,
    pub coordinate_padding: i32,
    pub has_place_hook: bool,
    pub place_hook_processed: bool,
    pub has_check_hook: bool,
    pub check_hook_processed: bool,
    pub specific_random_styles: Option<Vec<i32>>,
    pub coordinate_heights: Vec<i32>,
}

impl Data {
    /// `TileObjectData.GetTileData(type, style, alt)`, or None for a null entry.
    pub fn load(env: &dyn PlaceEnv, ty: i32, style: i32, alt: i32) -> Option<Data> {
        if env.call(op::DATA, &[ty, style, alt]) == 0 {
            return None;
        }
        let o = |k: i32| env.out(k);
        let anchor = |b: i32| Anchor { ty: o(b), tile_count: o(b + 1), check_start: o(b + 2) };
        let mut d = Data {
            width: o(0),
            height: o(1),
            origin_x: o(2),
            origin_y: o(3),
            random_style_range: o(4),
            alternates_count: o(5),
            direction: o(6),
            anchor_top: anchor(7),
            anchor_bottom: anchor(10),
            anchor_left: anchor(13),
            anchor_right: anchor(16),
            anchor_wall: o(19) != 0,
            flatten_anchors: o(20) != 0,
            style_wrap_limit: o(21),
            style_line_skip: o(22),
            style_horizontal: o(23) != 0,
            coordinate_full_width: o(24),
            coordinate_full_height: o(25),
            coordinate_width: o(26),
            coordinate_padding: o(27),
            has_place_hook: o(28) != 0,
            place_hook_processed: o(29) != 0,
            has_check_hook: o(30) != 0,
            check_hook_processed: o(31) != 0,
            ..Default::default()
        };
        let spec_len = o(32);
        let heights_len = o(33);
        d.coordinate_heights = (0..heights_len).map(|k| o(34 + k)).collect();
        if spec_len >= 0 {
            d.specific_random_styles = Some((0..spec_len).map(|k| o(34 + heights_len + k)).collect());
        }
        Some(d)
    }
}

/// The `TileObject` struct (pristine `TileObject.cs`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileObject {
    pub x_coord: i32,
    pub y_coord: i32,
    pub ty: i32,
    pub style: i32,
    pub alternate: i32,
    pub random: i32,
}

/// `TileObject.CanPlace(x, y, type, style, dir, out objectData, onlyCheck, forcedRandom)`; the third value is true where vanilla throws a NullReferenceException.
pub fn can_place(env: &dyn PlaceEnv, x: i32, y: i32, ty: i32, style: i32, dir: i32, only_check: bool, forced_random: Option<i32>) -> (bool, TileObject, bool) {
    can_place::run(env, x, y, ty, style, dir, only_check, forced_random)
}

/// `TileObject.Place(toBePlaced)`.
pub fn place(env: &dyn PlaceEnv, to_be_placed: &TileObject) -> bool {
    place::run(env, to_be_placed)
}

/// `WorldGen.IsTileReplaceable(x, y)`.
pub fn is_tile_replaceable(env: &dyn PlaceEnv, x: i32, y: i32) -> bool {
    replaceable::run(env, x, y)
}

pub(crate) fn tg(env: &dyn PlaceEnv, x: i32, y: i32, f: i32) -> i32 {
    env.call(op::TILE_GET_SAFE, &[x, y, f])
}

pub(crate) fn tset(env: &dyn PlaceEnv, s: i32, ty: i32) -> bool {
    env.call(op::SET, &[s, ty]) != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default, Clone)]
    struct T {
        ty: i32,
        active: bool,
        wall: i32,
        fx: i32,
        fy: i32,
    }

    /// A 1x1 object with a solid-tile anchor below it; tiles in a map; every call is logged.
    #[derive(Default)]
    struct Fake {
        tiles: RefCell<HashMap<(i32, i32), T>>,
        log: RefCell<Vec<(i32, Vec<i32>)>>,
        outs: RefCell<Vec<i32>>,
        random: i32,
    }

    impl PlaceEnv for Fake {
        fn call(&self, op: i32, a: &[i32]) -> i32 {
            match op {
                op::DATA => {
                    let mut o = vec![0; 34];
                    o[0] = 1; // width
                    o[1] = 1; // height
                    o[10] = anchor::SOLID_TILE; // bottom
                    o[11] = 1;
                    o[12] = 0;
                    o[24] = 18;
                    o[25] = 18;
                    o[26] = 16;
                    o[27] = 2;
                    o[32] = -1; // no specific random styles
                    o[33] = 1; // one coordinate height
                    o.push(16);
                    *self.outs.borrow_mut() = o;
                    1
                }
                op::OUT => self.outs.borrow()[a[0] as usize],
                op::FLAG => if a[0] == 8 { 4200 } else { 1200 },
                op::TILE_GET_SAFE | op::TILE_GET => {
                    let t = self.tiles.borrow().get(&(a[0], a[1])).cloned().unwrap_or_default();
                    match a[2] {
                        field::TYPE => t.ty,
                        field::ACTIVE | field::NACTIVE => t.active as i32,
                        field::WALL => t.wall,
                        field::FRAME_X => t.fx,
                        field::FRAME_Y => t.fy,
                        _ => 0,
                    }
                }
                op::TILE_EXISTS => self.tiles.borrow().contains_key(&(a[0], a[1])) as i32,
                op::TILE_SET_SAFE => {
                    let mut m = self.tiles.borrow_mut();
                    let t = m.entry((a[0], a[1])).or_default();
                    match a[2] {
                        field::ACTIVE => t.active = a[3] != 0,
                        field::TYPE => t.ty = a[3],
                        field::FRAME_X => t.fx = a[3],
                        field::FRAME_Y => t.fy = a[3],
                        _ => {}
                    }
                    0
                }
                op::SET => (a[0] == set::TILE_SOLID && a[1] == 1) as i32,
                op::LIQUID_PLACE | op::VALID_TILE_ANCHOR => 1,
                op::CALC_STYLE => a[1] * 3 + a[3].max(0),
                op::RAND_NEXT => self.random,
                _ => {
                    self.log.borrow_mut().push((op, a.to_vec()));
                    0
                }
            }
        }
    }

    #[test]
    fn can_place_needs_the_anchor_and_reports_the_object() {
        let f = Fake::default();
        f.tiles.borrow_mut().insert((100, 201), T { ty: 1, active: true, ..Default::default() });
        let (ok, o, nre) = can_place(&f, 100, 200, 7, 2, 1, false, None);
        assert!(ok && !nre);
        assert_eq!(o, TileObject { x_coord: 100, y_coord: 200, ty: 7, style: 2, alternate: 0, random: -1 });
        // no tile below: the anchor fails and the result is false (the object data is still filled in)
        let f = Fake::default();
        let (ok, _, _) = can_place(&f, 100, 200, 7, 2, 1, false, None);
        assert!(!ok);
        // an occupied cell is not free
        let f = Fake::default();
        f.tiles.borrow_mut().insert((100, 201), T { ty: 1, active: true, ..Default::default() });
        f.tiles.borrow_mut().insert((100, 200), T { ty: 1, active: true, ..Default::default() });
        assert!(!can_place(&f, 100, 200, 7, 2, 1, false, None).0);
        // too close to the world edge
        let f = Fake::default();
        assert!(!can_place(&f, 2, 200, 7, 0, 1, false, None).0);
    }

    #[test]
    fn can_place_only_check_marks_the_preview() {
        let f = Fake::default();
        f.tiles.borrow_mut().insert((100, 201), T { ty: 1, active: true, ..Default::default() });
        can_place(&f, 100, 200, 7, 0, 1, true, None);
        let log = f.log.borrow();
        assert_eq!(log[0].0, op::PC_RESET);
        assert_eq!(log[1].0, op::PV_RESET);
        assert_eq!(log[2], (op::PV_BEGIN, vec![7, 0, 0, 1, 2, 0, 0, 100, 200]));
        // the object cell and the anchor cell are both marked valid (1), the anchor one row below
        assert!(log.contains(&(op::PV_CELL, vec![0, 0, 1])) && log.contains(&(op::PV_CELL, vec![0, 1, 1])));
    }

    #[test]
    fn place_writes_the_frames_of_an_empty_cell() {
        let f = Fake::default();
        assert!(place(&f, &TileObject { x_coord: 10, y_coord: 20, ty: 7, style: 1, alternate: 0, random: 2 }));
        let t = f.tiles.borrow()[&(10, 20)].clone();
        // style 1 * 3 + random 2 = 5; vertical layout: frameY = 18 * 5; frameX 0
        assert_eq!((t.active, t.ty, t.fx, t.fy), (true, 7, 0, 90));
        // an active tile is left alone
        let f = Fake::default();
        f.tiles.borrow_mut().insert((10, 20), T { ty: 9, active: true, ..Default::default() });
        place(&f, &TileObject { x_coord: 10, y_coord: 20, ty: 7, style: 0, alternate: 0, random: -1 });
        assert_eq!(f.tiles.borrow()[&(10, 20)].ty, 9);
    }

    #[test]
    fn replaceable_rules() {
        let f = Fake::default();
        f.tiles.borrow_mut().insert((5, 5), T::default());
        f.tiles.borrow_mut().insert((5, 4), T { ty: 80, active: true, ..Default::default() });
        assert!(!is_tile_replaceable(&f, 5, 5)); // a cactus above blocks it
        f.tiles.borrow_mut().insert((5, 4), T::default());
        assert!(is_tile_replaceable(&f, 5, 5));
        f.tiles.borrow_mut().get_mut(&(5, 5)).unwrap().wall = 350;
        assert!(!is_tile_replaceable(&f, 5, 5));
        assert!(is_tile_replaceable(&f, 5, 0)); // y < 1 skips the checks
    }
}
