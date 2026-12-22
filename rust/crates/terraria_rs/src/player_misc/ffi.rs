//! The C ABI of the small player, mount and chest methods (plan 72 10b-9h2e). One host callback `op(code, a, b, c, args)` (`args` four
//! slots, floats as bits); field get/set use `player_visuals::fields`. When a host operation throws the host answers [`THREW`] and the
//! native side stops at once; the host rethrows.
use super::*;

pub mod op {
    pub const GET: i32 = 1;
    pub const SET: i32 = 2;
    /// `Main.tile[a, b]`: -1 null, else `type | active << 16`.
    pub const TILE: i32 = 3;
    /// As [`TILE`] but unchecked (a null entry throws on the host).
    pub const TILE_STRICT: i32 = 4;
    /// frameX | frameY << 16 (as u16 each) of `Main.tile[a, b]`, unchecked.
    pub const FRAME: i32 = 5;
    /// `Collision.SolidCollision(new Vector2(args0, args1), a, b)`.
    pub const SOLID_COLLISION: i32 = 6;
    pub const CLEAR_BLACKLIST: i32 = 7;
    pub const OWN_HOOK: i32 = 8;
    pub const KILL_PROJECTILE: i32 = 9;
    pub const RESET_FAILED_NO_SPACE: i32 = 10;
    pub const FIND_NO_SPACE: i32 = 11;
    pub const TELEPORT_FOUND: i32 = 12;
    pub const SYNC_TELEPORT: i32 = 13;
    pub const SHELLPHONE_SPAWN: i32 = 14;
    /// LX, LY, HX, HY in args.
    pub const TILE_REGION: i32 = 15;
    /// `Framing.GetTileSafely(a, b)`: `type | active << 16`.
    pub const TILE_SAFELY: i32 = 16;
    /// `Collision.CanHitLine(Center, 0, 0, new Vector2(args0, args1), 0, 0)`.
    pub const CAN_HIT_LINE: i32 = 17;
    pub const LAUNCH_MINECART_HOOK: i32 = 18;
    pub const MOUNT_HEIGHT_BOOST: i32 = 19;
    /// 1 with the size in args0/args1 when the override gives one, else 0.
    pub const MOUNT_SIZE_OVERRIDE: i32 = 20;
    pub const CAN_FIT: i32 = 21;
    /// `Collision.WetCollision(new Vector2(args0, args1), a, b)`.
    pub const WET_COLLISION: i32 = 22;
    pub const CAN_DISMOUNT: i32 = 23;
    pub const DISMOUNT: i32 = 24;
    pub const FIND_CHEST: i32 = 30;
    /// x, y, maxItems in args.
    pub const CHEST: i32 = 31;
    /// `Main.chest[a].item[b]`: -1 null, else 1 with type and stack in args.
    pub const CHEST_ITEM: i32 = 32;
    pub const CHEST_CLEAR_ITEMS: i32 = 33;
    pub const DESTROY_CHEST: i32 = 34;
    pub const CLEAR_TILE: i32 = 35;
    /// kind a at (args0, args1), chest number b.
    pub const SEND_CHEST_KILL: i32 = 36;
    /// the mimic type c at tile (a, b).
    pub const SPAWN_BIG_MIMIC: i32 = 37;
    pub const CUSTOM_PLACE: i32 = 38;
    /// -1 when `GetTileData(a, 0)` is null, else its Width.
    pub const TILE_DATA_WIDTH: i32 = 39;
    /// chest a, slot b, offsets args0/args1.
    pub const USE_GAS_TRAP: i32 = 40;
    /// tile (a, b), position args0/args1 (ints).
    pub const GAS_PROJECTILE: i32 = 41;
}

pub const THREW: i32 = i32::MIN;

pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, c: i32, args: *mut i32) -> i32;

struct HostEnv(HostOp);
struct Stop;

impl HostEnv {
    fn call(&self, code: i32, a: i32, b: i32, c: i32, args: &mut [i32; 4]) -> i32 {
        let r = (self.0)(code, a, b, c, args.as_mut_ptr());
        if r == THREW {
            std::panic::panic_any(Stop);
        }
        r
    }
    fn c(&self, code: i32, a: i32, b: i32) -> i32 {
        self.call(code, a, b, 0, &mut [0; 4])
    }
    fn fl2(&self, code: i32, a: i32, b: i32, x: f32, y: f32) -> i32 {
        self.call(code, a, b, 0, &mut [x.to_bits() as i32, y.to_bits() as i32, 0, 0])
    }
}

fn tile_of(v: i32) -> Option<(bool, i32)> {
    (v != -1).then_some((v & 1 << 16 != 0, v & 0xffff))
}

impl MiscEnv for HostEnv {
    fn get(&mut self, f: i32, a: i32) -> i32 {
        self.c(op::GET, f, a)
    }
    fn set(&mut self, f: i32, a: i32, v: i32) {
        self.call(op::SET, f, a, v, &mut [0; 4]);
    }
    fn tile(&mut self, x: i32, y: i32) -> Option<(bool, i32)> {
        tile_of(self.c(op::TILE, x, y))
    }
    fn tile_strict(&mut self, x: i32, y: i32) -> (bool, i32) {
        tile_of(self.c(op::TILE_STRICT, x, y)).unwrap_or((false, 0))
    }
    fn frame(&mut self, x: i32, y: i32) -> (i32, i32) {
        let v = self.c(op::FRAME, x, y);
        ((v & 0xffff) as i16 as i32, (v >> 16) as i16 as i32)
    }
    fn solid_collision(&mut self, x: f32, y: f32, w: i32, h: i32) -> bool {
        self.fl2(op::SOLID_COLLISION, w, h, x, y) != 0
    }
    fn clear_grappling_blacklist(&mut self) {
        self.c(op::CLEAR_BLACKLIST, 0, 0);
    }
    fn own_hook(&mut self, i: i32) -> bool {
        self.c(op::OWN_HOOK, i, 0) != 0
    }
    fn kill_projectile(&mut self, i: i32) {
        self.c(op::KILL_PROJECTILE, i, 0);
    }
    fn reset_failed_no_space(&mut self) {
        self.c(op::RESET_FAILED_NO_SPACE, 0, 0);
    }
    fn find_no_space_spot(&mut self) -> bool {
        self.c(op::FIND_NO_SPACE, 0, 0) != 0
    }
    fn teleport_found(&mut self) {
        self.c(op::TELEPORT_FOUND, 0, 0);
    }
    fn sync_teleport(&mut self) {
        self.c(op::SYNC_TELEPORT, 0, 0);
    }
    fn shellphone_spawn(&mut self) {
        self.c(op::SHELLPHONE_SPAWN, 0, 0);
    }
    fn tile_region(&mut self) -> (i32, i32, i32, i32) {
        let mut a = [0; 4];
        self.call(op::TILE_REGION, 0, 0, 0, &mut a);
        (a[0], a[1], a[2], a[3])
    }
    fn tile_safely(&mut self, x: i32, y: i32) -> (bool, i32) {
        tile_of(self.c(op::TILE_SAFELY, x, y)).unwrap_or((false, 0))
    }
    fn can_hit_line(&mut self, x: f32, y: f32) -> bool {
        self.fl2(op::CAN_HIT_LINE, 0, 0, x, y) != 0
    }
    fn launch_minecart_hook(&mut self, x: i32, y: i32) {
        self.c(op::LAUNCH_MINECART_HOOK, x, y);
    }
    fn mount_height_boost(&mut self, m: i32) -> i32 {
        self.c(op::MOUNT_HEIGHT_BOOST, m, 0)
    }
    fn mount_size_override(&mut self, m: i32) -> Option<(f32, f32)> {
        let mut a = [0; 4];
        let r = self.call(op::MOUNT_SIZE_OVERRIDE, m, 0, 0, &mut a);
        (r != 0).then(|| (f32::from_bits(a[0] as u32), f32::from_bits(a[1] as u32)))
    }
    fn can_fit(&mut self, x: f32, y: f32) -> bool {
        self.fl2(op::CAN_FIT, 0, 0, x, y) != 0
    }
    fn wet_collision(&mut self, x: f32, y: f32, w: i32, h: i32) -> bool {
        self.fl2(op::WET_COLLISION, w, h, x, y) != 0
    }
    fn can_dismount(&mut self) -> i32 {
        self.c(op::CAN_DISMOUNT, 0, 0)
    }
    fn dismount(&mut self) {
        self.c(op::DISMOUNT, 0, 0);
    }
    fn find_chest(&mut self, x: i32, y: i32) -> i32 {
        self.c(op::FIND_CHEST, x, y)
    }
    fn chest(&mut self, c: i32) -> (i32, i32, i32) {
        let mut a = [0; 4];
        self.call(op::CHEST, c, 0, 0, &mut a);
        (a[0], a[1], a[2])
    }
    fn chest_item(&mut self, c: i32, i: i32) -> Option<(i32, i32)> {
        let mut a = [0; 4];
        let r = self.call(op::CHEST_ITEM, c, i, 0, &mut a);
        (r != -1).then_some((a[0], a[1]))
    }
    fn chest_clear_items(&mut self, c: i32) {
        self.c(op::CHEST_CLEAR_ITEMS, c, 0);
    }
    fn destroy_chest(&mut self, x: i32, y: i32) {
        self.c(op::DESTROY_CHEST, x, y);
    }
    fn clear_tile(&mut self, x: i32, y: i32) {
        self.c(op::CLEAR_TILE, x, y);
    }
    fn send_chest_kill(&mut self, kind: i32, x: i32, y: i32, number: i32) {
        self.call(op::SEND_CHEST_KILL, kind, number, 0, &mut [x, y, 0, 0]);
    }
    fn spawn_big_mimic(&mut self, x: i32, y: i32, t: i32) {
        self.call(op::SPAWN_BIG_MIMIC, x, y, t, &mut [0; 4]);
    }
    fn custom_place(&mut self, t: i32) -> bool {
        self.c(op::CUSTOM_PLACE, t, 0) != 0
    }
    fn tile_data_width(&mut self, t: i32) -> Option<i32> {
        let v = self.c(op::TILE_DATA_WIDTH, t, 0);
        (v != -1).then_some(v)
    }
    fn use_gas_trap(&mut self, c: i32, i: i32, ox: i32, oy: i32) {
        self.call(op::USE_GAS_TRAP, c, i, 0, &mut [ox, oy, 0, 0]);
    }
    fn gas_projectile(&mut self, x: i32, y: i32, px: i32, py: i32) {
        self.call(op::GAS_PROJECTILE, x, y, 0, &mut [px, py, 0, 0]);
    }
}

/// The entry selector of [`trs_player_misc`].
pub mod entry {
    pub const CHANGE_DIR: i32 = 0;
    pub const REMOVE_ALL_GRAPPLING_HOOKS: i32 = 1;
    pub const PLAYER_NO_SPACE_TELEPORT: i32 = 2;
    pub const QUICK_MINECART: i32 = 3;
    pub const QUICK_MINECART_SNAP: i32 = 4;
    pub const IS_ROPE: i32 = 5;
    pub const CAN_MOUNT: i32 = 6;
    pub const TRY_DISMOUNT: i32 = 7;
    pub const BIG_MIMIC: i32 = 8;
    pub const GAS_TRAP: i32 = 9;
}

/// Runs one entry with arguments `a`, `b`, `c`; results in `out[0..3]`. 0 on success, 1 for a bad argument, 2 when a host operation threw,
/// 3 for a panic.
#[no_mangle]
pub extern "C" fn trs_player_misc(e: i32, a: i32, b: i32, c: i32, host: Option<HostOp>, out: *mut i32) -> i32 {
    let (Some(host), false) = (host, out.is_null()) else { return 1 };
    let mut env = HostEnv(host);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<[i32; 3]> {
        Some(match e {
            entry::CHANGE_DIR => {
                change_dir(&mut env, a);
                [0; 3]
            }
            entry::REMOVE_ALL_GRAPPLING_HOOKS => {
                remove_all_grappling_hooks(&mut env);
                [0; 3]
            }
            entry::PLAYER_NO_SPACE_TELEPORT => {
                player_no_space_teleport(&mut env);
                [0; 3]
            }
            entry::QUICK_MINECART => {
                quick_minecart(&mut env);
                [0; 3]
            }
            entry::QUICK_MINECART_SNAP => [quick_minecart_snap(&mut env) as i32, 0, 0],
            entry::IS_ROPE => {
                let (r, t, bo) = is_rope(&mut env, a, b, c);
                [r as i32, t, bo]
            }
            entry::CAN_MOUNT => [can_mount(&mut env, a) as i32, 0, 0],
            entry::TRY_DISMOUNT => [try_dismount_with_result(&mut env), 0, 0],
            entry::BIG_MIMIC => [big_mimic_summon_check(&mut env, a, b) as i32, 0, 0],
            entry::GAS_TRAP => [gas_trap_check(&mut env, a, b) as i32, 0, 0],
            _ => return None,
        })
    }));
    match r {
        Ok(None) => 1,
        Ok(Some(v)) => {
            // SAFETY: the host passes three ints of its own.
            unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out, 3) };
            0
        }
        Err(p) if p.is::<Stop>() => 2,
        Err(_) => 3,
    }
}
