//! The C ABI of `KillTile_MakeTileDust`'s choice (plan 72 10b-9a). The host (C# `TileDustBridge`) passes the tile position and
//! the fields of `tileCache` the function reads, and one operation callback: the random stream (`Main.rand`, so vanilla's single
//! stream and its order hold) and the few tile reads (`Main.tile[x, y]` for the tree and palm trunks, the liquid tile and the
//! tile below a type 529/530 block). The native grid is not touched: `Main.tile` is the native grid when it is live (the
//! rewriter's `tile-grid-native-write`), so the host's read gives the same tile.
use super::*;

/// `op` codes of the host callback.
pub mod op {
    /// `Main.rand.Next(a)`.
    pub const RAND_NEXT: i32 = 1;
    /// `Main.rand.Next(a, b)`.
    pub const RAND_RANGE: i32 = 2;
    /// `Main.tile[a, b]`: -1 for a null entry, else `type | active << 16 | tileSolid[type] << 17`.
    pub const TILE: i32 = 3;
    /// `WorldGen.SolidTile(a, b)`.
    pub const SOLID_TILE: i32 = 4;
    /// `Main.maxTilesX`.
    pub const MAX_TILES_X: i32 = 5;
}

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32) -> i32;

struct HostEnv(HostOp);

impl DustEnv for HostEnv {
    fn rand_next(&mut self, max: i32) -> i32 {
        (self.0)(op::RAND_NEXT, max, 0)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        (self.0)(op::RAND_RANGE, min, max)
    }
    fn tile(&mut self, x: i32, y: i32) -> Option<DustTile> {
        let v = (self.0)(op::TILE, x, y);
        if v < 0 {
            None
        } else {
            Some(DustTile { active: v & 0x10000 != 0, ty: v & 0xffff, solid: v & 0x20000 != 0 })
        }
    }
    fn solid_tile(&mut self, x: i32, y: i32) -> bool {
        (self.0)(op::SOLID_TILE, x, y) != 0
    }
    fn max_tiles_x(&self) -> i32 {
        (self.0)(op::MAX_TILES_X, 0, 0)
    }
}

/// `size_of::<DustSpawn>()`, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_tile_dust_layout() -> i32 {
    std::mem::size_of::<DustSpawn>() as i32
}

/// Runs the choice of `KillTile_MakeTileDust(i, j, tileCache)` and writes the spawn description to `out`. 0 on success, 1 for a bad
/// argument, 2 for a panic (the host then runs the managed body; no draw is made after the panic).
#[no_mangle]
pub extern "C" fn trs_tile_dust_choose(i: i32, j: i32, ty: i32, fx: i32, fy: i32, liq: i32, host: Option<HostOp>, out: *mut DustSpawn) -> i32 {
    let (Some(host), false) = (host, out.is_null()) else { return 1 };
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| choose(&Ctx { i, j, ty, fx, fy, liq }, &mut HostEnv(host))));
    match res {
        Ok(spawn) => {
            // SAFETY: the host passes its own record for the duration of the call.
            unsafe { *out = spawn };
            0
        }
        Err(_) => 2,
    }
}
