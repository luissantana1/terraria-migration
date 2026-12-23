//! The C ABI of `Player.TileInteractionsUse` (plan 72 10b-12a). One host callback `op(code, a, b, args)` (`args` ten slots, floats as bits). When a
//! host operation throws the host answers [`THREW`] and sets args[9] to [`THREW`] too; the native side stops at once and the host rethrows.
use super::*;

pub const THREW: i32 = i32::MIN;
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, args: *mut i32) -> i32;

struct HostEnv(HostOp);
struct Stop;

impl UseEnv for HostEnv {
    fn op(&mut self, code: i32, a: i32, b: i32, args: &mut [i32; ARGS]) -> i32 {
        let r = (self.0)(code, a, b, args.as_mut_ptr());
        // Both marks: a float's bits alone (-0.0) can be the first.
        if r == THREW && args[ARGS - 1] == THREW {
            std::panic::panic_any(Stop);
        }
        r
    }
}

/// The right click on tile (x, y). 0 done, 1 bad argument, 2 a host operation threw, 3 a panic, 4 declined (nothing done).
#[no_mangle]
pub extern "C" fn trs_tile_use(x: i32, y: i32, host: Option<HostOp>) -> i32 {
    let Some(host) = host else { return 1 };
    match std::panic::catch_unwind(|| run(&mut HostEnv(host), x, y)) {
        Ok(Outcome::Done) => 0,
        Ok(Outcome::Declined) => 4,
        Err(p) if p.is::<Stop>() => 2,
        Err(_) => 3,
    }
}
