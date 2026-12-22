//! The C ABI of the projectile's blast on tiles (plan 72 10b-9f part 1). The host (C# `ProjExplodeBridge`) packs [`ExplodeCtx`] and
//! passes one operation callback `op(code, a, b, c, d)`.
use super::*;

/// `op` codes of the host callback.
pub mod op {
    /// `Main.rand.Next(a)`.
    pub const RAND_NEXT: i32 = 1;
    /// `Main.tile[a, b]`: -1 for a null entry, else `type | active << 16 | nactive << 17 | halfBrick << 18 | slope << 19`.
    pub const TILE: i32 = 10;
    /// `Main.tile[a, b]` without a null check (a null entry raises `NullReferenceException` on the host); packed as [`TILE`].
    pub const TILE_STRICT: i32 = 14;
    /// `Main.tile[a, b].wall` without a null check.
    pub const WALL_STRICT: i32 = 15;
    /// `Main.tile[a, b].wall`, -1 for a null entry.
    pub const WALL: i32 = 11;
    /// `Main.tile[a, b].frameY`.
    pub const FRAME_Y: i32 = 12;
    /// Tile sets of type `a`: bit 0 `Main.tileDungeon[a] || TileID.Sets.BasicChest[a]`, bit 1 `TileID.Sets.CrackedBricks[a]`.
    pub const TILE_SETS: i32 = 13;
    /// `WorldGen.KillTile(a, b)`.
    pub const KILL_TILE: i32 = 20;
    /// `WorldGen.KillWall(a, b)`.
    pub const KILL_WALL: i32 = 21;
    /// `NetMessage.SendData(17, -1, -1, null, a, b, c, d)`.
    pub const SEND_TILE: i32 = 22;
    /// `WorldGen.PlaceTile(a, b, c, mute: false, forced: true)` (1 or 0).
    pub const PLACE_TILE: i32 = 23;
    /// `WorldGen.SlopeTile(a, b)`.
    pub const SLOPE_TILE: i32 = 24;
    /// `WorldGen.BlockBelowMakesSandFall(a, b)` (1 or 0).
    pub const SAND_FALL: i32 = 25;
    /// `WorldGen.SolidTile3(a, b)` (1 or 0).
    pub const SOLID_TILE3: i32 = 26;
    /// The type-109 distance test against `Player.FindClosest` (1 or 0).
    pub const FAR_FROM_CLOSEST: i32 = 27;
    /// `Item.RequestNewItem(GetItemSource_DropAsItem(), ..., a, b, 0, ...)` with [`item_flag`] bits `c`.
    pub const REQUEST_ITEM: i32 = 28;
    /// `WorldGen.Convert(a, b, c, 4)`.
    pub const CONVERT: i32 = 29;
    /// `AchievementsHelper.CurrentlyMining = a != 0`.
    pub const MINING: i32 = 30;
    /// `SoundEngine.PlaySound(SoundID.Item127, position)`.
    pub const SOUND_ITEM127: i32 = 31;
    /// `Dust.NewDust(position, 16, 16, a)`.
    pub const DUST16: i32 = 32;
}

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, c: i32, d: i32) -> i32;

struct HostEnv(HostOp);

impl HostEnv {
    fn call(&self, code: i32, a: i32, b: i32, c: i32, d: i32) -> i32 {
        (self.0)(code, a, b, c, d)
    }
}

impl ExplodeEnv for HostEnv {
    fn rand_next(&mut self, max: i32) -> i32 {
        self.call(op::RAND_NEXT, max, 0, 0, 0)
    }
    fn tile(&mut self, i: i32, j: i32) -> Option<Tile> {
        let v = self.call(op::TILE, i, j, 0, 0);
        (v >= 0).then(|| Tile { ty: v & 0xffff, active: v & 1 << 16 != 0, nactive: v & 1 << 17 != 0, half_brick: v & 1 << 18 != 0, slope: (v >> 19) & 7 })
    }
    fn tile_strict(&mut self, i: i32, j: i32) -> Tile {
        let v = self.call(op::TILE_STRICT, i, j, 0, 0).max(0);
        Tile { ty: v & 0xffff, active: v & 1 << 16 != 0, nactive: v & 1 << 17 != 0, half_brick: v & 1 << 18 != 0, slope: (v >> 19) & 7 }
    }
    fn wall_strict(&mut self, i: i32, j: i32) -> i32 {
        self.call(op::WALL_STRICT, i, j, 0, 0).max(0)
    }
    fn wall(&mut self, i: i32, j: i32) -> Option<i32> {
        let v = self.call(op::WALL, i, j, 0, 0);
        (v >= 0).then_some(v)
    }
    fn frame_y(&mut self, i: i32, j: i32) -> i32 {
        self.call(op::FRAME_Y, i, j, 0, 0)
    }
    fn dungeon_or_chest(&mut self, t: i32) -> bool {
        self.call(op::TILE_SETS, t, 0, 0, 0) & 1 != 0
    }
    fn cracked(&mut self, t: i32) -> bool {
        self.call(op::TILE_SETS, t, 0, 0, 0) & 2 != 0
    }
    fn kill_tile(&mut self, i: i32, j: i32) {
        self.call(op::KILL_TILE, i, j, 0, 0);
    }
    fn kill_wall(&mut self, i: i32, j: i32) {
        self.call(op::KILL_WALL, i, j, 0, 0);
    }
    fn send_tile(&mut self, kind: i32, i: i32, j: i32, extra: i32) {
        self.call(op::SEND_TILE, kind, i, j, extra);
    }
    fn place_tile(&mut self, i: i32, j: i32, t: i32) -> bool {
        self.call(op::PLACE_TILE, i, j, t, 0) != 0
    }
    fn slope_tile(&mut self, i: i32, j: i32) {
        self.call(op::SLOPE_TILE, i, j, 0, 0);
    }
    fn block_below_makes_sand_fall(&mut self, i: i32, j: i32) -> bool {
        self.call(op::SAND_FALL, i, j, 0, 0) != 0
    }
    fn solid_tile3(&mut self, i: i32, j: i32) -> bool {
        self.call(op::SOLID_TILE3, i, j, 0, 0) != 0
    }
    fn far_from_closest_player(&mut self) -> bool {
        self.call(op::FAR_FROM_CLOSEST, 0, 0, 0, 0) != 0
    }
    fn request_item(&mut self, t: i32, stack: i32, flags: i32) {
        self.call(op::REQUEST_ITEM, t, stack, flags, 0);
    }
    fn convert(&mut self, i: i32, j: i32, conversion: i32) {
        self.call(op::CONVERT, i, j, conversion, 0);
    }
    fn set_mining(&mut self, on: bool) {
        self.call(op::MINING, on as i32, 0, 0, 0);
    }
    fn sound_item127(&mut self) {
        self.call(op::SOUND_ITEM127, 0, 0, 0, 0);
    }
    fn dust16(&mut self, t: i32) {
        self.call(op::DUST16, t, 0, 0, 0);
    }
}

/// `size_of::<ExplodeCtx>()`, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_proj_explode_layout() -> i32 {
    std::mem::size_of::<ExplodeCtx>() as i32
}

fn guard<T>(ctx: *const ExplodeCtx, host: Option<HostOp>, f: impl FnOnce(&ExplodeCtx, &mut HostEnv) -> T) -> Result<T, i32> {
    let (Some(host), false) = (host, ctx.is_null()) else { return Err(1) };
    // SAFETY: the host passes its own context for the duration of the call.
    let c = unsafe { *ctx };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&c, &mut HostEnv(host)))).map_err(|_| 2)
}

fn status(r: Result<(), i32>) -> i32 {
    r.err().unwrap_or(0)
}

/// `Projectile.Kill_ExplodeTiles()`. 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_proj_kill_explode_tiles(ctx: *const ExplodeCtx, host: Option<HostOp>) -> i32 {
    status(guard(ctx, host, kill_explode_tiles))
}

/// `Projectile.ExplodeTiles(new Vector2(cx, cy), radius, minI, maxI, minJ, maxJ, wallSplode, explodeHardmodeOres)`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_proj_explode_tiles(ctx: *const ExplodeCtx, cx: f32, cy: f32, radius: i32, min_i: i32, max_i: i32, min_j: i32, max_j: i32, wall_splode: i32, hard_ores: i32, host: Option<HostOp>) -> i32 {
    status(guard(ctx, host, |c, e| explode_tiles(c, e, cx, cy, radius, min_i, max_i, min_j, max_j, wall_splode != 0, hard_ores != 0)))
}

/// `Projectile.ExplodeCrackedTiles(new Vector2(cx, cy), radius, minI, maxI, minJ, maxJ)`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_proj_explode_cracked_tiles(ctx: *const ExplodeCtx, cx: f32, cy: f32, radius: i32, min_i: i32, max_i: i32, min_j: i32, max_j: i32, host: Option<HostOp>) -> i32 {
    status(guard(ctx, host, |c, e| explode_cracked_tiles(c, e, cx, cy, radius, min_i, max_i, min_j, max_j)))
}

/// `Projectile.ShouldWallExplode(new Vector2(cx, cy), radius, minI, maxI, minJ, maxJ)`, written to `out` (1 or 0).
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_proj_should_wall_explode(ctx: *const ExplodeCtx, cx: f32, cy: f32, radius: i32, min_i: i32, max_i: i32, min_j: i32, max_j: i32, host: Option<HostOp>, out: *mut i32) -> i32 {
    if out.is_null() {
        return 1;
    }
    match guard(ctx, host, |_, e| should_wall_explode(e, cx, cy, radius, min_i, max_i, min_j, max_j)) {
        Ok(v) => {
            // SAFETY: checked above; the host's own slot.
            unsafe { *out = v as i32 };
            0
        }
        Err(s) => s,
    }
}

/// `Projectile.CanExplodeTile(x, y, explodeHardmodeOres)`, written to `out` (1 or 0).
#[no_mangle]
pub extern "C" fn trs_proj_can_explode_tile(ctx: *const ExplodeCtx, x: i32, y: i32, hard_ores: i32, host: Option<HostOp>, out: *mut i32) -> i32 {
    if out.is_null() {
        return 1;
    }
    match guard(ctx, host, |c, e| can_explode_tile(c, e, x, y, hard_ores != 0)) {
        Ok(v) => {
            // SAFETY: as above.
            unsafe { *out = v as i32 };
            0
        }
        Err(s) => s,
    }
}
