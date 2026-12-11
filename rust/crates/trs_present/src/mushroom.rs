//! Plan 69, L3 part 3: the client-kept `Main.SmoothedMushroomLightInfluence` (decisions row "7g4 SmoothedMushroomLightInfluence",
//! approved 2026-12-11). Vanilla: `SceneMetrics` counts the active mushroom tiles (types 70, 71, 72, 528) in the zone scanned
//! around the local player (`ZoneScanSize` at the player's tile, `SceneMetrics.ScanTiles`, Main.cs `UpdateSceneMetrics`), and
//! `Main.Draw` (once per drawn frame, Main.cs 63312-63337) moves the smoothed value toward `count / MushroomTileMax` by 0.01 a
//! frame (down 0.02 when there are none), clamped to 0-1. The value is client-kept: no snapshot field carries it.

/// `SceneMetrics.MushroomTileMax`.
pub const MUSHROOM_TILE_MAX: i32 = 160;

/// `SceneMetrics.ZoneScanSize`: `AssumedConstantScreenSize` (1920 x 1200) / 16 + `ZoneScanPadding` (25) * 2 - 1.
pub const ZONE_SCAN_SIZE: (i32, i32) = (1920 / 16 + 25 * 2 - 1, 1200 / 16 + 25 * 2 - 1);

/// The mushroom tile types of `SceneMetrics.AggregateTileCounts` (70, 71, 72, 528).
pub fn is_mushroom_tile(tile_type: u16) -> bool {
    matches!(tile_type, 70 | 71 | 72 | 528)
}

/// The active mushroom tiles in the scan zone of a player whose centre is `centre_px` (world pixels). Vanilla's
/// `TileCenter = Center.ToTileCoordinates().ClampedInWorld()` (the clamp of Y uses `maxTilesX`, as Utils.cs 1961 does), the
/// zone `Utils.CenteredRectangle(TileCenter, ZoneScanSize)` clamped to the world (`WorldUtils.ClampToWorld`), and the count
/// of its active tiles (`tile(x, y)` returns the tile's type and whether it is active).
pub fn zone_count(width: i32, height: i32, centre_px: [f32; 2], tile: impl Fn(i32, i32) -> (u16, bool)) -> i32 {
    let cx = ((centre_px[0] / 16.0) as i32).clamp(0, width - 1);
    let cy = ((centre_px[1] / 16.0) as i32).clamp(0, width - 1);
    let left0 = cx - ZONE_SCAN_SIZE.0 / 2;
    let top0 = cy - ZONE_SCAN_SIZE.1 / 2;
    // WorldUtils.ClampToWorld: each edge clamped to 0..=max (Left and Top from the start, Right and Bottom from the end).
    let left = left0.clamp(0, width);
    let top = top0.clamp(0, height);
    let right = (left0 + ZONE_SCAN_SIZE.0).clamp(0, width);
    let bottom = (top0 + ZONE_SCAN_SIZE.1).clamp(0, height);
    let mut n = 0;
    for x in left..right {
        for y in top..bottom {
            let (t, active) = tile(x, y);
            if active && is_mushroom_tile(t) {
                n += 1;
            }
        }
    }
    n
}

/// The client-kept smoothed value (`Main.SmoothedMushroomLightInfluence`), starting at 0 as the field does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SmoothedMushroom(pub f32);

impl SmoothedMushroom {
    /// One drawn frame of `Main.Draw` (Main.cs 63312-63337): `num6 = count / MushroomTileMax`, then the step, then the clamp.
    pub fn advance(&mut self, count: i32) {
        let num6 = count as f32 / MUSHROOM_TILE_MAX as f32;
        let mut num7 = self.0;
        if num6 > 0.0 {
            if num6 > num7 {
                num7 += 0.01;
            }
            if num6 < num7 {
                num7 -= 0.01;
            }
        } else {
            num7 -= 0.02;
        }
        self.0 = num7.clamp(0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_moves_a_hundredth_toward_the_target_and_falls_by_two_hundredths_without_tiles() {
        let mut m = SmoothedMushroom::default();
        m.advance(160); // target 1.0: up by 0.01
        assert!((m.0 - 0.01).abs() < 1e-7);
        m.advance(0); // no tiles: down by 0.02, clamped at 0
        assert_eq!(m.0, 0.0);
        m.advance(80); // target 0.5, from 0: up
        assert!((m.0 - 0.01).abs() < 1e-7);
    }

    #[test]
    fn the_zone_counts_only_active_mushroom_tiles_inside_the_scan_box() {
        // A 300 x 300 world; the player at tile (150, 150) = px (2400, 2400). The box is 169 x 124 around it.
        let tile = |x: i32, y: i32| -> (u16, bool) {
            match (x, y) {
                (150, 150) => (70, true),   // inside, active mushroom
                (151, 150) => (71, false),  // inactive: not counted
                (152, 150) => (5, true),    // dirt: not a mushroom
                (160, 150) => (528, true),  // inside
                (0, 0) => (70, true),       // outside the box
                _ => (0, false),
            }
        };
        assert_eq!(zone_count(300, 300, [2400.0, 2400.0], tile), 2);
    }
}
