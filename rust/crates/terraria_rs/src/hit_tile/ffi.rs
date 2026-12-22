//! The C ABI of `HitTile` (plan 72 10b-9h2c). Each export takes the pinned `data` and `order` arrays and `bufferLocation` of one managed
//! `HitTile` and one host callback `op(code, a, b, out)`. When a host operation throws (vanilla's statement would have thrown there), the host
//! records the exception and answers [`THREW`]; the native side then stops at once (an unwinding panic, caught here), so no write after that point
//! reaches the buffer, as in vanilla, and the host rethrows.
use super::*;

pub mod op {
    /// `HitTile.rand.Next(a)`.
    pub const HIT_RAND_NEXT: i32 = 1;
    pub const LAST_CRACK: i32 = 2;
    pub const SET_LAST_CRACK: i32 = 3;
    /// `Main.rand.NextDouble()` written to `out`.
    pub const MAIN_RAND_DOUBLE: i32 = 4;
    /// `Main.tile[a, b]`: -1 for a null entry, else `active | wall << 1`.
    pub const TILE: i32 = 5;
    /// Raise the `NullReferenceException` of a null tile dereferenced.
    pub const NULL_TILE: i32 = 6;
}

/// The host's answer when the operation threw.
pub const THREW: i32 = i32::MIN;

pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, out: *mut f64) -> i32;

struct HostEnv(HostOp);

impl HostEnv {
    fn call(&self, code: i32, a: i32, b: i32) -> i32 {
        let mut d = 0.0f64;
        let r = (self.0)(code, a, b, &mut d);
        if r == THREW {
            std::panic::panic_any(Stop);
        }
        r
    }
}

/// The unwinding payload of a host exception (not a bug).
struct Stop;

impl HitEnv for HostEnv {
    fn hit_rand_next(&mut self, max: i32) -> i32 {
        self.call(op::HIT_RAND_NEXT, max, 0)
    }
    fn last_crack(&mut self) -> i32 {
        self.call(op::LAST_CRACK, 0, 0)
    }
    fn set_last_crack(&mut self, v: i32) {
        self.call(op::SET_LAST_CRACK, v, 0);
    }
    fn main_rand_double(&mut self) -> f64 {
        let mut d = 0.0f64;
        let r = (self.0)(op::MAIN_RAND_DOUBLE, 0, 0, &mut d);
        if r == THREW {
            std::panic::panic_any(Stop);
        }
        d
    }
    fn tile(&mut self, x: i32, y: i32) -> Option<(bool, i32)> {
        let v = self.call(op::TILE, x, y);
        (v != -1).then_some((v & 1 != 0, v >> 1))
    }
    fn null_tile(&mut self) {
        self.call(op::NULL_TILE, 0, 0);
        std::panic::panic_any(Stop);
    }
}

/// The method selector of [`trs_hit_tile`].
pub mod method {
    pub const TRY_FINDING: i32 = 0;
    pub const TRY_CLEARING_AND_PRUNING: i32 = 1;
    pub const HIT_OBJECT: i32 = 2;
    pub const UPDATE_POSITION: i32 = 3;
    pub const ADD_DAMAGE: i32 = 4;
    pub const CLEAR: i32 = 5;
    pub const PRUNE: i32 = 6;
    pub const CLEAR_THIS_TILE: i32 = 7;
}

/// `size_of::<HitObj>()`, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_hit_tile_layout() -> i32 {
    std::mem::size_of::<HitObj>() as i32
}

/// Runs one `HitTile` method ([`method`]) on the buffer with the arguments `a`, `b`, `c`; its return value (when it has one) in `*result`.
/// 0 on success, 1 for a bad argument, 2 when a host operation threw (the host rethrows), 3 for a panic (a bug), 4 for vanilla's
/// `IndexOutOfRangeException` (the host throws it).
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_hit_tile(m: i32, data: *mut HitObj, order: *mut i32, buffer_location: *mut i32, a: i32, b: i32, c: i32, host: Option<HostOp>, result: *mut i32) -> i32 {
    let (Some(host), false, false, false, false) = (host, data.is_null(), order.is_null(), buffer_location.is_null(), result.is_null()) else { return 1 };
    // SAFETY: the host pins both arrays (501 elements each) and its `bufferLocation` and `result` slots for the duration of the call.
    let mut buf = unsafe { Buf { data: std::slice::from_raw_parts_mut(data, SLOTS), order: std::slice::from_raw_parts_mut(order, SLOTS), buffer_location: &mut *buffer_location } };
    let mut env = HostEnv(host);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match m {
        method::TRY_FINDING => buf.try_finding(a, b, c),
        method::TRY_CLEARING_AND_PRUNING => {
            buf.try_clearing_and_pruning(a, b, c, &mut env);
            0
        }
        method::HIT_OBJECT => buf.hit_object(a, b, c),
        method::UPDATE_POSITION => {
            buf.update_position(a, b, c);
            0
        }
        method::ADD_DAMAGE => buf.add_damage(a, b, c != 0, &mut env),
        method::CLEAR => {
            buf.clear(a, &mut env);
            0
        }
        method::PRUNE => {
            buf.prune(&mut env);
            0
        }
        method::CLEAR_THIS_TILE => {
            buf.clear_this_tile(a, b, &mut env);
            0
        }
        _ => i32::MIN,
    }));
    match r {
        Ok(i32::MIN) => 1,
        Ok(v) => {
            // SAFETY: as above.
            unsafe { *result = v };
            0
        }
        Err(p) if p.is::<Stop>() => 2,
        Err(p) if p.is::<OutOfRange>() => 4,
        Err(_) => 3,
    }
}
