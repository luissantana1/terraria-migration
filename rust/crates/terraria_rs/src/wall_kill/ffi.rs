//! The C ABI of breaking a wall (plan 72 10b-9h2). One host callback `op(code, a, b)` for the random stream.
use super::*;

pub mod op {
    /// `Main.rand.Next(a)`.
    pub const RAND_NEXT: i32 = 1;
    /// `Main.rand.Next(a, b)`.
    pub const RAND_RANGE: i32 = 2;
}

pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32) -> i32;

struct HostEnv(HostOp);

impl WallDustEnv for HostEnv {
    fn rand_next(&mut self, max: i32) -> i32 {
        (self.0)(op::RAND_NEXT, max, 0)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        (self.0)(op::RAND_RANGE, min, max)
    }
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
