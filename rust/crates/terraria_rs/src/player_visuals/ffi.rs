//! The C ABI of the player visuals (plan 72 10b-9h2d). One host callback `op(code, f, a, v, args)`: field get/set by id ([`super::fields`]), the
//! random stream and the managed calls. When a host operation throws, the host answers [`THREW`] and the native side stops at once (an unwinding
//! panic, caught here); the host rethrows.
use super::*;

pub mod op {
    /// Field `f` (index `a`) as an int.
    pub const GET: i32 = 1;
    /// Field `f` (index `a`) = `v`.
    pub const SET: i32 = 2;
    /// `Main.rand.Next(a)`.
    pub const RAND_NEXT: i32 = 3;
    pub const MOUNT_CAN_HOVER: i32 = 10;
    pub const MOUNT_TRY_FLIGHT: i32 = 11;
    pub const MOUNT_UPDATE_FRAME: i32 = 12;
    pub const MOUNT_TRY_LANDING: i32 = 13;
    pub const MOUNT_GROUNDED_FRAME: i32 = 14;
    /// The mount-flight dust at `args` (x, y, speed x, speed y as float bits).
    pub const MOUNT_DUST: i32 = 15;
    /// `SetCompositeArmBack(true, Full, rotation)` with the rotation's bits in `v`.
    pub const FOOTBALL_ARM: i32 = 16;
}

pub const THREW: i32 = i32::MIN;

pub type HostOp = extern "C" fn(op: i32, f: i32, a: i32, v: i32, args: *mut i32) -> i32;

struct HostEnv(HostOp);
struct Stop;

impl HostEnv {
    fn call(&self, code: i32, f: i32, a: i32, v: i32, args: &mut [i32; 4]) -> i32 {
        let r = (self.0)(code, f, a, v, args.as_mut_ptr());
        if r == THREW {
            std::panic::panic_any(Stop);
        }
        r
    }
    fn simple(&self, code: i32, a: i32) -> i32 {
        self.call(code, 0, a, 0, &mut [0; 4])
    }
}

impl VisualEnv for HostEnv {
    fn get(&mut self, f: i32, a: i32) -> i32 {
        self.call(op::GET, f, a, 0, &mut [0; 4])
    }
    fn set(&mut self, f: i32, a: i32, v: i32) {
        self.call(op::SET, f, a, v, &mut [0; 4]);
    }
    fn rand_next(&mut self, max: i32) -> i32 {
        self.simple(op::RAND_NEXT, max)
    }
    fn mount_can_hover(&mut self) -> bool {
        self.simple(op::MOUNT_CAN_HOVER, 0) != 0
    }
    fn mount_try_beginning_flight(&mut self, state: i32) {
        self.simple(op::MOUNT_TRY_FLIGHT, state);
    }
    fn mount_update_frame(&mut self, state: i32) {
        self.simple(op::MOUNT_UPDATE_FRAME, state);
    }
    fn mount_try_landing(&mut self) {
        self.simple(op::MOUNT_TRY_LANDING, 0);
    }
    fn mount_grounded_frame(&mut self) -> i32 {
        self.simple(op::MOUNT_GROUNDED_FRAME, 0)
    }
    fn mount_dust(&mut self, x: f32, y: f32, sx: f32, sy: f32) {
        let mut args = [x.to_bits() as i32, y.to_bits() as i32, sx.to_bits() as i32, sy.to_bits() as i32];
        self.call(op::MOUNT_DUST, 0, 0, 0, &mut args);
    }
    fn football_arm(&mut self, rotation: f32) {
        self.call(op::FOOTBALL_ARM, 0, 0, rotation.to_bits() as i32, &mut [0; 4]);
    }
}

/// The entry selector of [`trs_player_visuals`].
pub mod entry {
    pub const UPDATE_VISIBLE_ACCESSORIES: i32 = 0;
    pub const SET_ARMOR_EFFECT_VISUALS: i32 = 1;
    pub const APPLY_ARMOR_SOUND_AND_DUST: i32 = 2;
    pub const SHOULD_DRAW_FOOTBALL: i32 = 3;
    pub const HERMES_AND_ARMOR_SOUND: i32 = 4;
    pub const FOOTBALL: i32 = 5;
    pub const MOUNT_BLOCK: i32 = 6;
}

/// Runs one entry ([`entry`]); a bool result in `*result`. 0 on success, 1 for a bad argument, 2 when a host operation threw, 3 for a panic.
#[no_mangle]
pub extern "C" fn trs_player_visuals(e: i32, host: Option<HostOp>, result: *mut i32) -> i32 {
    let (Some(host), false) = (host, result.is_null()) else { return 1 };
    let mut env = HostEnv(host);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match e {
        entry::UPDATE_VISIBLE_ACCESSORIES => {
            update_visible_accessories(&mut env);
            0
        }
        entry::SET_ARMOR_EFFECT_VISUALS => {
            set_armor_effect_visuals(&mut env);
            0
        }
        entry::APPLY_ARMOR_SOUND_AND_DUST => {
            apply_armor_sound_and_dust_changes(&mut env);
            0
        }
        entry::SHOULD_DRAW_FOOTBALL => should_draw_football(&mut env) as i32,
        entry::HERMES_AND_ARMOR_SOUND => {
            hermes_and_armor_sound(&mut env);
            0
        }
        entry::FOOTBALL => {
            football(&mut env);
            0
        }
        entry::MOUNT_BLOCK => {
            mount_block(&mut env);
            0
        }
        _ => -1,
    }));
    match r {
        Ok(-1) => 1,
        Ok(v) => {
            // SAFETY: the host passes its own slot for the duration of the call.
            unsafe { *result = v };
            0
        }
        Err(p) if p.is::<Stop>() => 2,
        Err(_) => 3,
    }
}

/// `Player.SetMatch`: `out[0]` the result, `out[1]` the new `somethingSpecial` (0/1) or -1 when it is not set. 0 on success, 1 for a bad
/// argument.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_set_match(slot: i32, head: i32, body: i32, legs: i32, male: i32, mount_active: i32, mount_type: i32, out: *mut i32) -> i32 {
    if out.is_null() {
        return 1;
    }
    let (r, s) = set_match(slot, head, body, legs, male != 0, (mount_active != 0, mount_type));
    // SAFETY: the host passes two ints of its own.
    unsafe {
        *out = r;
        *out.add(1) = s.map_or(-1, |b| b as i32);
    }
    0
}
