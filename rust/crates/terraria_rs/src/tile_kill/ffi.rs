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
