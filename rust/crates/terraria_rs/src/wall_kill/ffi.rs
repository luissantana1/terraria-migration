//! The C ABI of breaking a wall (plan 72 10b-9h2). One host callback `op(code, a, b, c)`: the random stream and `KillWall`'s managed calls.
use super::*;

pub mod op {
    /// `Main.rand.Next(a)`.
    pub const RAND_NEXT: i32 = 1;
    /// `Main.rand.Next(a, b)`.
    pub const RAND_RANGE: i32 = 2;
    /// `Main.maxTilesX` (a 0) or `Main.maxTilesY` (a 1).
    pub const MAX_TILES: i32 = 10;
    pub const TILE_EXISTS: i32 = 11;
    pub const NEW_TILE: i32 = 12;
    pub const WALL: i32 = 13;
    pub const WALL_DUNGEON: i32 = 14;
    /// Bit 0 `NPC.downedBoss3`, bit 1 `NPC.downedGolemBoss`.
    pub const DOWNED: i32 = 15;
    /// The break sound `c` at tile (a, b).
    pub const PLAY_SOUND: i32 = 16;
    /// The dust at tile (a, b): `c` = variant | (dust type + 1) << 8.
    pub const SPAWN_DUST: i32 = 17;
    /// `Item.NewItem(GetItemSource_FromWallBreak(a, b), a * 16, b * 16, 16, 16, c)`.
    pub const NEW_ITEM: i32 = 18;
    pub const CLEAR_WALL: i32 = 19;
    pub const SQUARE_WALL_FRAME: i32 = 20;
    pub const FRAMES_ON_KILL_WALL: i32 = 21;
    pub const TILE_FRAME: i32 = 22;
}

pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, c: i32) -> i32;

struct HostEnv(HostOp);

impl WallDustEnv for HostEnv {
    fn rand_next(&mut self, max: i32) -> i32 {
        (self.0)(op::RAND_NEXT, max, 0, 0)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        (self.0)(op::RAND_RANGE, min, max, 0)
    }
}

impl KillWallEnv for HostEnv {
    fn max_tiles(&mut self) -> (i32, i32) {
        ((self.0)(op::MAX_TILES, 0, 0, 0), (self.0)(op::MAX_TILES, 1, 0, 0))
    }
    fn tile_exists(&mut self, i: i32, j: i32) -> bool {
        (self.0)(op::TILE_EXISTS, i, j, 0) != 0
    }
    fn new_tile(&mut self, i: i32, j: i32) {
        (self.0)(op::NEW_TILE, i, j, 0);
    }
    fn wall(&mut self, i: i32, j: i32) -> i32 {
        (self.0)(op::WALL, i, j, 0)
    }
    fn wall_dungeon(&mut self, w: i32) -> bool {
        (self.0)(op::WALL_DUNGEON, w, 0, 0) != 0
    }
    fn downed(&mut self) -> (bool, bool) {
        let v = (self.0)(op::DOWNED, 0, 0, 0);
        (v & 1 != 0, v & 2 != 0)
    }
    fn play_sound(&mut self, i: i32, j: i32, kind: i32) {
        (self.0)(op::PLAY_SOUND, i, j, kind);
    }
    fn spawn_dust(&mut self, i: i32, j: i32, variant: i32, num: i32) {
        (self.0)(op::SPAWN_DUST, i, j, variant | (num + 1) << 8);
    }
    fn new_item(&mut self, i: i32, j: i32, t: i32) {
        (self.0)(op::NEW_ITEM, i, j, t);
    }
    fn clear_wall(&mut self, i: i32, j: i32) {
        (self.0)(op::CLEAR_WALL, i, j, 0);
    }
    fn square_wall_frame(&mut self, i: i32, j: i32) {
        (self.0)(op::SQUARE_WALL_FRAME, i, j, 0);
    }
    fn frames_on_kill_wall(&mut self, i: i32, j: i32) -> bool {
        (self.0)(op::FRAMES_ON_KILL_WALL, i, j, 0) != 0
    }
    fn tile_frame(&mut self, i: i32, j: i32) {
        (self.0)(op::TILE_FRAME, i, j, 0);
    }
}

fn guard(host: Option<HostOp>, f: impl FnOnce(&mut HostEnv) -> i32) -> i32 {
    let Some(host) = host else { return -2 };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut HostEnv(host)))).unwrap_or(-3)
}

/// `WorldGen.KillWall(i, j, fail)`: 0; -2 for a bad argument, -3 for a panic.
#[no_mangle]
pub extern "C" fn trs_kill_wall(i: i32, j: i32, fail: i32, host: Option<HostOp>) -> i32 {
    guard(host, |e| {
        kill_wall(e, i, j, fail != 0);
        0
    })
}

/// `KillWall_CheckFailure(fail, tileCache)` for wall `w`: 1 or 0; -2/-3 as above.
#[no_mangle]
pub extern "C" fn trs_wall_check_failure(fail: i32, w: i32, host: Option<HostOp>) -> i32 {
    guard(host, |e| check_failure(e, fail != 0, w) as i32)
}

/// `KillWall_DropItems(i, j, tileCache)` for wall `w`: 0; -2/-3 as above.
#[no_mangle]
pub extern "C" fn trs_wall_drop_items(i: i32, j: i32, w: i32, host: Option<HostOp>) -> i32 {
    guard(host, |e| {
        drop_items(e, i, j, w);
        0
    })
}

/// `KillWall_GetItemDrops(tileCache)` for wall `w`.
#[no_mangle]
pub extern "C" fn trs_wall_item_drop(w: i32) -> i32 {
    gen::item_drop(w)
}

/// `KillWall_MakeWallDust`'s choice for wall `w`: the spawn variant in `out[0]`, the dust type in `out[1]`. 0 on success, 1 for a bad
/// argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_wall_dust_choose(w: i32, host: Option<HostOp>, out: *mut i32) -> i32 {
    let (Some(host), false) = (host, out.is_null()) else { return 1 };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| make_wall_dust(w, &mut HostEnv(host)))) {
        Ok((v, n)) => {
            // SAFETY: the host passes two ints of its own for the duration of the call.
            unsafe {
                *out = v;
                *out.add(1) = n;
            }
            0
        }
        Err(_) => 2,
    }
}

/// `KillWall_PlaySounds`' choice for wall `w` ([`sound`]).
#[no_mangle]
pub extern "C" fn trs_wall_sound(w: i32) -> i32 {
    wall_sound(w)
}
