//! The C ABI of `WorldGen.KillTile` (plan 72 10b-9h1): 9c's host callback `(op, args, n) -> i32` (`tile_place::ffi::HostOp`), with the ops of
//! [`super::op`] added.
use super::*;
use crate::tile_place::ffi::HostOp;

struct HostEnv(HostOp);

impl PlaceEnv for HostEnv {
    fn call(&self, op: i32, a: &[i32]) -> i32 {
        (self.0)(op, a.as_ptr(), a.len() as i32)
    }
}

/// Runs `WorldGen.KillTile(i, j, fail, effectOnly, noItem)`. 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_kill_tile(i: i32, j: i32, fail: i32, effect_only: i32, no_item: i32, host: Option<HostOp>) -> i32 {
    let Some(host) = host else { return 1 };
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| kill_tile(&HostEnv(host), i, j, fail != 0, effect_only != 0, no_item != 0)));
    if res.is_ok() { 0 } else { 2 }
}

fn run_i(host: Option<HostOp>, f: impl FnOnce(&HostEnv) -> i32) -> i32 {
    let Some(host) = host else { return -2 };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&HostEnv(host)))).unwrap_or(-3)
}

/// `WorldGen.CanKillTile(i, j, out blockDamaged)`: bit 0 the result, bit 1 `blockDamaged`; -2 for a bad argument, -3 for a panic.
#[no_mangle]
pub extern "C" fn trs_can_kill_tile(i: i32, j: i32, host: Option<HostOp>) -> i32 {
    run_i(host, |e| {
        let (r, d) = can_kill_tile(e, i, j);
        r as i32 | (d as i32) << 1
    })
}

/// `WorldGen.CanKillTile(i, j, context)`: 1 or 0 (`mowing` for `MowingTheGrass`); -2/-3 as above.
#[no_mangle]
pub extern "C" fn trs_can_kill_tile_ctx(i: i32, j: i32, mowing: i32, host: Option<HostOp>) -> i32 {
    run_i(host, |e| can_kill_tile_ctx(e, i, j, mowing != 0) as i32)
}

/// The wire tools (`kind` 0..3 wires, 4 actuator; `place` 1 for Place*): 1 or 0; -2/-3 as above.
#[no_mangle]
pub extern "C" fn trs_wire_tool(i: i32, j: i32, kind: i32, place: i32, host: Option<HostOp>) -> i32 {
    run_i(host, |e| wire_tool(e, i, j, kind, place != 0) as i32)
}

/// `Wiring.Actuate(i, j)`: 1 or 0; -2/-3 as above.
#[no_mangle]
pub extern "C" fn trs_actuate(i: i32, j: i32, host: Option<HostOp>) -> i32 {
    run_i(host, |e| actuate(e, i, j) as i32)
}
