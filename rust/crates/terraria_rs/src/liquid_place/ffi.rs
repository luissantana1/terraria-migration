//! The C ABI of `WorldGen.PlaceLiquid` and the body of `Liquid.AddWater` (plan 72 10b-9g1). The host (C# `LiquidPlaceBridge`) packs
//! [`LiquidCtx`] and passes one operation callback `op(code, a, b, c)`.
use super::*;

/// `op` codes of the host callback.
pub mod op {
    /// `Main.tile[a, b]`: -1 for null, else `type | active << 16 | nactive << 17 | checkingLiquid << 18 | lava << 19 | liquidType << 20 |
    /// liquid << 24` (the liquid as its unsigned byte in the top bits).
    pub const TILE: i32 = 1;
    /// Bit 0 `Main.tileSolid[a]`, bit 1 `Main.tileSolidTop[a]`.
    pub const SOLID: i32 = 2;
    pub const SET_LIQUID_TYPE: i32 = 3;
    pub const SET_LIQUID: i32 = 4;
    pub const SQUARE_TILE_FRAME: i32 = 5;
    pub const SEND_WATER: i32 = 6;
    pub const PLACE_TILE_MUTE: i32 = 7;
    /// `NetMessage.SendTileSquare(-1, a, b, (TileChangeType)c)`.
    pub const SEND_TILE_SQUARE: i32 = 8;
    pub const RECORD_REFERENCE: i32 = 10;
    /// `Liquid.numLiquid` when `a == 0`, `Liquid.curMaxLiquid` when `a == 1`.
    pub const LIQUID_COUNT: i32 = 11;
    pub const ADD_BUFFER: i32 = 12;
    pub const APPEND_LIQUID: i32 = 13;
    pub const NET_SEND_LIQUID: i32 = 14;
    /// `c != 0`: `CheckLavaDeath(Main.tile[a, b])`, else `CheckWaterDeath`.
    pub const LIQUID_DEATH: i32 = 15;
    pub const KILL_TILE: i32 = 16;
    pub const SEND_KILL: i32 = 17;
}

pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, c: i32) -> i32;

struct HostEnv(HostOp);

impl LiquidEnv for HostEnv {
    fn tile(&mut self, x: i32, y: i32) -> Option<LTile> {
        let v = (self.0)(op::TILE, x, y, 0);
        if v == -1 {
            return None;
        }
        let u = v as u32;
        Some(LTile {
            ty: (u & 0xffff) as i32,
            active: u & 1 << 16 != 0,
            nactive: u & 1 << 17 != 0,
            checking: u & 1 << 18 != 0,
            lava: u & 1 << 19 != 0,
            liquid_type: ((u >> 20) & 0xf) as i32,
            liquid: (u >> 24) as i32,
        })
    }
    fn solid(&mut self, t: i32) -> (bool, bool) {
        let v = (self.0)(op::SOLID, t, 0, 0);
        (v & 1 != 0, v & 2 != 0)
    }
    fn set_liquid_type(&mut self, x: i32, y: i32, t: i32) {
        (self.0)(op::SET_LIQUID_TYPE, x, y, t);
    }
    fn set_liquid(&mut self, x: i32, y: i32, amount: i32) {
        (self.0)(op::SET_LIQUID, x, y, amount);
    }
    fn square_tile_frame(&mut self, x: i32, y: i32) {
        (self.0)(op::SQUARE_TILE_FRAME, x, y, 0);
    }
    fn send_water(&mut self, x: i32, y: i32) {
        (self.0)(op::SEND_WATER, x, y, 0);
    }
    fn place_tile_mute(&mut self, x: i32, y: i32, t: i32) {
        (self.0)(op::PLACE_TILE_MUTE, x, y, t);
    }
    fn send_tile_square(&mut self, x: i32, y: i32, change: i32) {
        (self.0)(op::SEND_TILE_SQUARE, x, y, change);
    }
    fn record_reference(&mut self, x: i32, y: i32) {
        (self.0)(op::RECORD_REFERENCE, x, y, 0);
    }
    fn liquid_counts(&mut self) -> (i32, i32) {
        ((self.0)(op::LIQUID_COUNT, 0, 0, 0), (self.0)(op::LIQUID_COUNT, 1, 0, 0))
    }
    fn add_buffer(&mut self, x: i32, y: i32) {
        (self.0)(op::ADD_BUFFER, x, y, 0);
    }
    fn append_liquid(&mut self, x: i32, y: i32) {
        (self.0)(op::APPEND_LIQUID, x, y, 0);
    }
    fn net_send_liquid(&mut self, x: i32, y: i32) {
        (self.0)(op::NET_SEND_LIQUID, x, y, 0);
    }
    fn liquid_death(&mut self, x: i32, y: i32, lava: bool) -> bool {
        (self.0)(op::LIQUID_DEATH, x, y, lava as i32) != 0
    }
    fn kill_tile(&mut self, x: i32, y: i32) {
        (self.0)(op::KILL_TILE, x, y, 0);
    }
    fn send_kill(&mut self, x: i32, y: i32) {
        (self.0)(op::SEND_KILL, x, y, 0);
    }
}

#[no_mangle]
pub extern "C" fn trs_liquid_place_layout() -> i32 {
    std::mem::size_of::<LiquidCtx>() as i32
}

fn guard(ctx: *const LiquidCtx, host: Option<HostOp>, f: impl FnOnce(&LiquidCtx, &mut HostEnv) -> i32) -> i32 {
    let (Some(host), false) = (host, ctx.is_null()) else { return -2 };
    // SAFETY: the host passes its own context for the duration of the call.
    let c = unsafe { *ctx };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&c, &mut HostEnv(host)))).unwrap_or(-3)
}

/// `WorldGen.PlaceLiquid(x, y, liquidType, amount)`: 1 or 0; -2 for a bad argument, -3 for a panic.
#[no_mangle]
pub extern "C" fn trs_liquid_place(ctx: *const LiquidCtx, x: i32, y: i32, liquid_type: i32, amount: i32, host: Option<HostOp>) -> i32 {
    guard(ctx, host, |c, e| place_liquid(c, e, x, y, liquid_type as u8, amount as u8) as i32)
}

/// The body of `Liquid.AddWater(x, y)`: 0; -2 for a bad argument, -3 for a panic.
#[no_mangle]
pub extern "C" fn trs_liquid_add_water(ctx: *const LiquidCtx, x: i32, y: i32, host: Option<HostOp>) -> i32 {
    guard(ctx, host, |c, e| {
        add_water(c, e, x, y);
        0
    })
}
