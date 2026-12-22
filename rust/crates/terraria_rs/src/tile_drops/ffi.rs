//! The C ABI of `KillTile_GetItemDrops` (plan 72 10b-9b). One host callback carries the random stream, the tile reads and every managed helper; see `op`.
use super::*;

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, c: i32, d: i32) -> i32;

struct HostEnv(HostOp);

impl DropEnv for HostEnv {
    fn rand_next(&mut self, max: i32) -> i32 {
        (self.0)(op::RAND_NEXT, max, 0, 0, 0)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        (self.0)(op::RAND_RANGE, min, max, 0, 0)
    }
    fn tile(&mut self, x: i32, y: i32) -> Option<DustTile> {
        let v = (self.0)(op::TILE, x, y, 0, 0);
        if v < 0 {
            None
        } else {
            Some(DustTile {
                active: v & 0x10000 != 0,
                ty: v & 0xffff,
                solid: v & 0x20000 != 0,
            })
        }
    }
    fn call4(&mut self, op: i32, a: i32, b: i32, c: i32, d: i32) -> i32 {
        (self.0)(op, a, b, c, d)
    }
}

/// `size_of::<Drops>()`, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_tile_drops_layout() -> i32 {
    std::mem::size_of::<Drops>() as i32
}

/// Runs `KillTile_GetItemDrops` and writes the `out` values to `out`. 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_tile_drops_run(
    x: i32,
    y: i32,
    ty: i32,
    fx: i32,
    fy: i32,
    include_large: i32,
    host: Option<HostOp>,
    out: *mut Drops,
) -> i32 {
    let (Some(host), false) = (host, out.is_null()) else {
        return 1;
    };
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run(
            &Ctx {
                x,
                y,
                ty,
                fx,
                fy,
                include_large: include_large != 0,
            },
            &mut HostEnv(host),
        )
    }));
    match res {
        Ok(d) => {
            // SAFETY: the host passes its own record for the duration of the call.
            unsafe { *out = d };
            0
        }
        Err(_) => 2,
    }
}
