//! Plan 72, 10b-9g1: placing and adding liquid, native. `WorldGen.PlaceLiquid` (pristine WorldGen.cs 4495-4546) with
//! `Liquid.GetLiquidMergeTypes` and `WorldGen.GetLiquidChangeType`, and the body of `Liquid.AddWater` (Liquid.cs 1169-1216; in the trees
//! the body is `AddWaterCSharp`, behind the liquid module's native admission gate).
//!
//! The decisions are here. The managed game stays behind [`LiquidEnv`]: the tile reads and writes on `Main.tile`, `SquareTileFrame`,
//! `PlaceTile`, the liquid list (`Main.liquid[numLiquid]`, `numLiquid`, `LiquidBuffer.AddBuffer`), the water and lava death checks of
//! `TileObjectData`, `KillTile` and the sends.

pub mod ffi;

/// One tile as the host reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LTile {
    pub ty: i32,
    pub active: bool,
    pub nactive: bool,
    pub liquid: i32,
    pub liquid_type: i32,
    pub checking: bool,
    pub lava: bool,
}

pub trait LiquidEnv {
    /// `Main.tile[x, y]`; `None` for a null entry.
    fn tile(&mut self, x: i32, y: i32) -> Option<LTile>;
    /// (`Main.tileSolid[t]`, `Main.tileSolidTop[t]`).
    fn solid(&mut self, t: i32) -> (bool, bool);
    fn set_liquid_type(&mut self, x: i32, y: i32, t: i32);
    fn set_liquid(&mut self, x: i32, y: i32, amount: i32);
    fn square_tile_frame(&mut self, x: i32, y: i32);
    /// `NetMessage.sendWater(x, y)`.
    fn send_water(&mut self, x: i32, y: i32);
    /// `WorldGen.PlaceTile(x, y, t, mute: true)`.
    fn place_tile_mute(&mut self, x: i32, y: i32, t: i32);
    /// `NetMessage.SendTileSquare(-1, x, y, (TileChangeType)change)`.
    fn send_tile_square(&mut self, x: i32, y: i32, change: i32);
    // AddWater
    /// `LiquidBridge.RecordReferenceAddWater(x, y)` (the liquid module's reference record; a no-op when it is not recording).
    fn record_reference(&mut self, x: i32, y: i32);
    /// (`Liquid.numLiquid`, `Liquid.curMaxLiquid`).
    fn liquid_counts(&mut self) -> (i32, i32);
    fn add_buffer(&mut self, x: i32, y: i32);
    /// `tile.checkingLiquid(true); tile.skipLiquid(false)`, then `Main.liquid[numLiquid]` = (kill 0, x, y, delay 0) and `numLiquid++`.
    fn append_liquid(&mut self, x: i32, y: i32);
    /// `Liquid.NetSendLiquid(x, y)`.
    fn net_send_liquid(&mut self, x: i32, y: i32);
    /// `TileObjectData.CheckLavaDeath(tile)` when `lava`, else `CheckWaterDeath(tile)`.
    fn liquid_death(&mut self, x: i32, y: i32, lava: bool) -> bool;
    fn kill_tile(&mut self, x: i32, y: i32);
    /// `NetMessage.SendData(17, -1, -1, null, 0, x, y)`.
    fn send_kill(&mut self, x: i32, y: i32);
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiquidCtx {
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub net_mode: i32,
    /// `WorldGen.isGeneratingOrLoadingWorld`.
    pub generating: i32,
}

/// `Liquid.GetLiquidMergeTypes(...)`: (liquidMergeTileType, liquidMergeType).
pub fn liquid_merge_types(this: i32, water: bool, lava: bool, honey: bool, shimmer: bool) -> (i32, i32) {
    let (mut tile, mut kind) = (56, this);
    if (this != 0) & water {
        match this {
            1 => tile = 56,
            2 => tile = 229,
            3 => tile = 659,
            _ => {}
        }
        kind = 0;
    }
    if (this != 1) & lava {
        match this {
            0 => tile = 56,
            2 => tile = 230,
            3 => tile = 659,
            _ => {}
        }
        kind = 1;
    }
    if (this != 2) & honey {
        match this {
            0 => tile = 229,
            1 => tile = 230,
            3 => tile = 659,
            _ => {}
        }
        kind = 2;
    }
    if (this != 3) & shimmer {
        if matches!(this, 0..=2) {
            tile = 659;
        }
        kind = 3;
    }
    (tile, kind)
}

/// `WorldGen.GetLiquidChangeType(liquidType, otherLiquidType)` as the `TileChangeType` value.
pub fn liquid_change_type(a: i32, b: i32) -> i32 {
    let pair = |x: i32, y: i32| (a == x && b == y) || (a == y && b == x);
    if pair(0, 1) {
        1
    } else if pair(0, 2) {
        2
    } else if pair(1, 2) {
        3
    } else if pair(0, 3) {
        4
    } else if pair(1, 3) {
        5
    } else if pair(2, 3) {
        6
    } else {
        0
    }
}

/// `WorldGen.PlaceLiquid(x, y, liquidType, amount)`.
pub fn place_liquid(c: &LiquidCtx, env: &mut impl LiquidEnv, x: i32, y: i32, liquid_type: u8, amount: u8) -> bool {
    if x < 0 || x >= c.max_tiles_x || y < 0 || y >= c.max_tiles_y {
        return false;
    }
    let Some(tile) = env.tile(x, y) else { return false };
    let b = tile.liquid_type;
    if tile.nactive {
        let (solid, top) = env.solid(tile.ty);
        if solid && !top {
            return false;
        }
    }
    let lt = liquid_type as i32;
    if tile.liquid == 0 || lt == b {
        env.set_liquid_type(x, y, lt);
        let mut amount = amount as i32;
        if amount + tile.liquid > 255 {
            amount = (255 - tile.liquid) as u8 as i32;
        }
        env.set_liquid(x, y, (tile.liquid + amount) as u8 as i32);
        env.square_tile_frame(x, y);
        if c.net_mode != 0 {
            env.send_water(x, y);
        }
        return true;
    }
    let (merge_tile, _) = liquid_merge_types(lt, b == 0, b == 1, b == 2, b == 3);
    if merge_tile != 0 {
        env.set_liquid(x, y, 0);
        env.set_liquid_type(x, y, 0);
        env.place_tile_mute(x, y, merge_tile);
        env.square_tile_frame(x, y);
        if c.net_mode != 0 {
            env.send_tile_square(x, y, liquid_change_type(lt, b));
        }
        return true;
    }
    false
}

/// The body of `Liquid.AddWater(x, y)` (`AddWaterCSharp` in the trees).
pub fn add_water(c: &LiquidCtx, env: &mut impl LiquidEnv, x: i32, y: i32) {
    let Some(tile) = env.tile(x, y) else { return };
    if tile.checking || x >= c.max_tiles_x - 5 || y >= c.max_tiles_y - 5 || x < 5 || y < 5 || tile.liquid == 0 {
        return;
    }
    if tile.nactive {
        let (solid, top) = env.solid(tile.ty);
        if solid && tile.ty != 546 && !top {
            return;
        }
    }
    env.record_reference(x, y);
    let (num, cur_max) = env.liquid_counts();
    if num >= cur_max - 1 {
        env.add_buffer(x, y);
        return;
    }
    env.append_liquid(x, y);
    if c.net_mode == 2 {
        env.net_send_liquid(x, y);
    }
    if !tile.active || c.generating != 0 {
        return;
    }
    if env.liquid_death(x, y, tile.lava) {
        env.kill_tile(x, y);
        if c.net_mode == 2 {
            env.send_kill(x, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_types_match_the_switches() {
        assert_eq!(liquid_merge_types(0, false, true, false, false), (56, 1));
        assert_eq!(liquid_merge_types(2, true, false, false, false), (229, 0));
        assert_eq!(liquid_merge_types(1, false, false, true, false), (230, 2));
        assert_eq!(liquid_merge_types(3, true, false, false, false), (659, 0));
        assert_eq!(liquid_merge_types(0, false, false, false, true), (659, 3));
        // Nothing nearby: the default 56, so PlaceLiquid's merge branch always runs.
        assert_eq!(liquid_merge_types(1, false, false, false, false), (56, 1));
        assert_eq!(liquid_change_type(3, 1), 5);
        assert_eq!(liquid_change_type(2, 2), 0);
    }
}
