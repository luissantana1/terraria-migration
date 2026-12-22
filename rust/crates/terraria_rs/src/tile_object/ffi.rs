//! The C ABI of `TileObject.CanPlace`, `TileObject.Place` and `WorldGen.IsTileReplaceable` (plan 72 10b-9d): one host callback `(op, args, n) -> i32`.
use super::*;

pub type HostOp = extern "C" fn(op: i32, args: *const i32, n: i32) -> i32;

struct HostEnv(HostOp);

impl PlaceEnv for HostEnv {
    fn call(&self, op: i32, a: &[i32]) -> i32 {
        (self.0)(op, a.as_ptr(), a.len() as i32)
    }
}

/// `size_of::<TileObject>()`.
#[no_mangle]
pub extern "C" fn trs_tile_object_layout() -> i32 {
    std::mem::size_of::<TileObject>() as i32
}

/// `TileObject.CanPlace`; writes the result to `*result` and the `out` object to `*out`. `forced_random_has` 0/1. 0 ok, 1 bad argument, 2 panic, 3 vanilla would throw (the host then runs the managed body for this call).
#[no_mangle]
pub extern "C" fn trs_tile_object_can_place(x: i32, y: i32, ty: i32, style: i32, dir: i32, only_check: i32, forced_random_has: i32, forced_random: i32, host: Option<HostOp>, out: *mut TileObject, result: *mut i32) -> i32 {
    let (Some(host), false, false) = (host, out.is_null(), result.is_null()) else { return 1 };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| can_place(&HostEnv(host), x, y, ty, style, dir, only_check != 0, if forced_random_has != 0 { Some(forced_random) } else { None })));
    match r {
        Ok((_, _, true)) => 3,
        Ok((ok, obj, false)) => {
            // SAFETY: the host passes its own variables for the duration of the call.
            unsafe {
                *out = obj;
                *result = ok as i32;
            }
            0
        }
        Err(_) => 2,
    }
}

/// `TileObject.Place`.
#[no_mangle]
pub extern "C" fn trs_tile_object_place(obj: *const TileObject, host: Option<HostOp>, result: *mut i32) -> i32 {
    let (Some(host), false, false) = (host, obj.is_null(), result.is_null()) else { return 1 };
    // SAFETY: the host passes its own struct for the duration of the call.
    let o = unsafe { *obj };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| place(&HostEnv(host), &o))) {
        Ok(ok) => {
            unsafe { *result = ok as i32 };
            0
        }
        Err(_) => 2,
    }
}

/// `WorldGen.IsTileReplaceable`.
#[no_mangle]
pub extern "C" fn trs_is_tile_replaceable(x: i32, y: i32, host: Option<HostOp>, result: *mut i32) -> i32 {
    let (Some(host), false) = (host, result.is_null()) else { return 1 };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| is_tile_replaceable(&HostEnv(host), x, y))) {
        Ok(ok) => {
            unsafe { *result = ok as i32 };
            0
        }
        Err(_) => 2,
    }
}
