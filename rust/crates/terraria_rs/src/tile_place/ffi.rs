//! The C ABI of `PlaceTile` and `KillTile_PlaySounds` (plan 72 10b-9c): one host callback `(op, args, n) -> i32`; see `op` and `h`.
use super::*;

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, args: *const i32, n: i32) -> i32;

struct HostEnv(HostOp);

impl PlaceEnv for HostEnv {
    fn call(&self, op: i32, a: &[i32]) -> i32 {
        (self.0)(op, a.as_ptr(), a.len() as i32)
    }
}

/// Runs `WorldGen.PlaceTile`; the result is written to `*out` (1 or 0). 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_place_tile(i: i32, j: i32, ty: i32, mute: i32, forced: i32, plr: i32, style: i32, host: Option<HostOp>, out: *mut i32) -> i32 {
    let (Some(host), false) = (host, out.is_null()) else { return 1 };
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| place_tile(&HostEnv(host), i, j, ty, mute != 0, forced != 0, plr, style)));
    match res {
        Ok(r) => {
            // SAFETY: the host passes its own variable for the duration of the call.
            unsafe { *out = r as i32 };
            0
        }
        Err(_) => 2,
    }
}

/// Runs `WorldGen.KillTile_PlaySounds`. 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_kill_tile_play_sounds(i: i32, j: i32, fail: i32, tile_type: i32, frame_x: i32, host: Option<HostOp>) -> i32 {
    let Some(host) = host else { return 1 };
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| kill_tile_play_sounds(&HostEnv(host), i, j, fail != 0, tile_type, frame_x)));
    if res.is_ok() { 0 } else { 2 }
}
