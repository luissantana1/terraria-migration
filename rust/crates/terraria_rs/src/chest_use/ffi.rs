//! The C ABI of the chest writers (plan 72 10b-12b): one entry number, eight argument words, one result, one host callback (as `tile_use::ffi`).
use super::*;

pub const THREW: i32 = i32::MIN;
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, args: *mut i32) -> i32;

struct HostEnv(HostOp);
struct Stop;

impl Env for HostEnv {
    fn op(&mut self, code: i32, a: i32, b: i32, args: &mut [i32; ARGS]) -> i32 {
        let r = (self.0)(code, a, b, args.as_mut_ptr());
        if r == THREW && args[ARGS - 1] == THREW {
            std::panic::panic_any(Stop);
        }
        r
    }
}

/// Runs entry `entry` ([`super::entry`]) on `args` (eight words). 0 done, 1 bad argument, 2 a host operation threw, 3 a panic.
///
/// # Safety
/// `args` points at eight readable words and `out` at a writable one, or they are null (status 1).
#[no_mangle]
pub unsafe extern "C" fn trs_chest_use(entry: i32, args: *const i32, out: *mut i32, host: Option<HostOp>) -> i32 {
    let (Some(host), false, false) = (host, args.is_null(), out.is_null()) else { return 1 };
    // SAFETY: the caller's contract.
    let v = unsafe { *(args as *const [i32; 8]) };
    match std::panic::catch_unwind(|| run(&mut HostEnv(host), entry, v)) {
        Ok(Some(r)) => {
            // SAFETY: the caller's contract.
            unsafe { *out = r };
            0
        }
        Ok(None) => 1,
        Err(p) if p.is::<Stop>() => 2,
        Err(_) => 3,
    }
}
