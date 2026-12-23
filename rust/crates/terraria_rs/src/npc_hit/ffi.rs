//! The C ABI of the native `NPC.HitEffect` (plan 72 10b-10a). The host (C# `NpcHitBridge`) packs [`HitNpc`] and passes one operation
//! callback `op(code, a, b, args)`: `args` is a block of 16 `i32` slots (floats as their bits) for the calls with many arguments, and the
//! snapshot itself for [`op::REFRESH`]. An operation's value comes back in `args[RESULT]`; when a host operation throws the host answers [`THREW`]; the native body stops at once and the bridge
//! rethrows the managed exception.
use super::*;

/// `op` codes of the host callback.
pub mod op {
    /// `Main.rand.Next(a)`.
    pub const RAND_NEXT: i32 = 1;
    /// `Main.rand.Next(a, b)`.
    pub const RAND_RANGE: i32 = 2;
    /// `Main.rand.NextDouble()`: the bits in `args[0]` (low) and `args[1]` (high).
    pub const RAND_DOUBLE: i32 = 3;
    /// `Dust.NewDust(new Vector2(args[0], args[1]), args[2], args[3], args[4], args[5], args[6], args[7], color args[8], args[9])`
    /// (`a != 0`: `Dust.NewDustDirect`, the index of the dust it returns).
    pub const NEW_DUST: i32 = 10;
    /// `Dust.NewDustPerfect(new Vector2(args[0], args[1]), args[2], args[3] != 0 ? new Vector2(args[4], args[5]) : null, args[6],
    /// color args[7], args[8])`: the dust's index.
    pub const NEW_DUST_PERFECT: i32 = 12;
    /// `Dust.CloneDust(a).dustIndex`.
    pub const CLONE_DUST: i32 = 13;
    /// `Main.dust[a]` field `b` (`dustf`).
    pub const DUST_GET: i32 = 14;
    /// `Main.dust[a]` field `b` = `args[0]`.
    pub const DUST_SET: i32 = 15;
    /// `Gore.NewGore(new Vector2(args[0], args[1]), new Vector2(args[2], args[3]), args[4], args[5])` (`a != 0`: `Gore.NewGorePerfect`).
    pub const NEW_GORE: i32 = 20;
    /// `Main.gore[a]` field `b` (`goref`).
    pub const GORE_GET: i32 = 22;
    /// `Main.gore[a]` field `b` = `args[0]`.
    pub const GORE_SET: i32 = 23;
    /// Refill the snapshot (`args` points at it).
    pub const REFRESH: i32 = 30;
    /// `Main.npc[a]` field `b` (`npcf`), index `args[0]`.
    pub const NPC_GET: i32 = 31;
    /// `Main.npc[a]` field `b`, index `args[0]` = `args[1]` (`POSITION`: x `args[1]`, y `args[2]`).
    pub const NPC_SET: i32 = 32;
    /// `Main.npc[a].AddBuff(b, args[0])`.
    pub const ADD_BUFF: i32 = 33;
    /// The rare call `a` (`call`) with argument `b`.
    pub const CALL: i32 = 40;
    /// The call `a` (`call`) with its arguments in `args` (its outputs come back there).
    pub const CALL_WITH: i32 = 41;
}

/// A host operation threw. Every other answer is 0, with the operation's value in `args[RESULT]` (a value can have any bits).
pub const THREW: i32 = i32::MIN;
/// The `args` slot of an operation's value.
pub const RESULT: usize = 14;

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, args: *mut i32) -> i32;

pub(crate) struct HostEnv {
    op: HostOp,
    npc: HitNpc,
    args: [i32; 16],
}

pub(crate) struct Stop;

impl HostEnv {
    pub(crate) fn new(op: HostOp, npc: HitNpc) -> Self {
        HostEnv { op, npc, args: [0; 16] }
    }
    fn call_op(&mut self, code: i32, a: i32, b: i32) -> i32 {
        let r = (self.op)(code, a, b, self.args.as_mut_ptr());
        if r == THREW {
            std::panic::resume_unwind(Box::new(Stop));
        }
        self.args[RESULT]
    }
    fn refresh(&mut self) {
        let r = (self.op)(op::REFRESH, 0, 0, &mut self.npc as *mut HitNpc as *mut i32);
        if r == THREW {
            std::panic::resume_unwind(Box::new(Stop));
        }
    }
}

impl HitEnv for HostEnv {
    fn npc(&self) -> &HitNpc {
        &self.npc
    }
    fn rand_next(&mut self, max: i32) -> i32 {
        self.call_op(op::RAND_NEXT, max, 0)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        self.call_op(op::RAND_RANGE, min, max)
    }
    fn rand_double(&mut self) -> f64 {
        self.call_op(op::RAND_DOUBLE, 0, 0);
        f64::from_bits(self.args[0] as u32 as u64 | (self.args[1] as u32 as u64) << 32)
    }
    fn new_dust(&mut self, direct: bool, pos: V2, w: i32, h: i32, ty: i32, sx: f32, sy: f32, alpha: i32, color: Color, scale: f32) -> i32 {
        self.args[..10].copy_from_slice(&[bits(pos.0), bits(pos.1), w, h, ty, bits(sx), bits(sy), alpha, color as i32, bits(scale)]);
        self.call_op(op::NEW_DUST, direct as i32, 0)
    }
    fn new_dust_perfect(&mut self, pos: V2, ty: i32, vel: Option<V2>, alpha: i32, color: Color, scale: f32) -> i32 {
        let (has, v) = match vel {
            Some(v) => (1, v),
            None => (0, (0.0, 0.0)),
        };
        self.args[..9].copy_from_slice(&[bits(pos.0), bits(pos.1), ty, has, bits(v.0), bits(v.1), alpha, color as i32, bits(scale)]);
        self.call_op(op::NEW_DUST_PERFECT, 0, 0)
    }
    fn clone_dust(&mut self, i: i32) -> i32 {
        self.call_op(op::CLONE_DUST, i, 0)
    }
    fn dust_get(&mut self, i: i32, f: i32) -> i32 {
        self.call_op(op::DUST_GET, i, f)
    }
    fn dust_set(&mut self, i: i32, f: i32, v: i32) {
        self.args[0] = v;
        self.call_op(op::DUST_SET, i, f);
    }
    fn new_gore(&mut self, perfect: bool, pos: V2, vel: V2, ty: i32, scale: f32) -> i32 {
        self.args[..6].copy_from_slice(&[bits(pos.0), bits(pos.1), bits(vel.0), bits(vel.1), ty, bits(scale)]);
        self.call_op(op::NEW_GORE, perfect as i32, 0)
    }
    fn gore_get(&mut self, i: i32, f: i32) -> i32 {
        self.call_op(op::GORE_GET, i, f)
    }
    fn gore_set(&mut self, i: i32, f: i32, v: i32) {
        self.args[0] = v;
        self.call_op(op::GORE_SET, i, f);
    }
    fn npc_get(&mut self, j: i32, f: i32, k: i32) -> i32 {
        self.args[0] = k;
        self.call_op(op::NPC_GET, j, f)
    }
    fn npc_set(&mut self, j: i32, f: i32, k: i32, v: i32, v2: i32) {
        self.args[..3].copy_from_slice(&[k, v, v2]);
        self.call_op(op::NPC_SET, j, f);
        self.refresh();
    }
    fn add_buff(&mut self, j: i32, ty: i32, time: i32) {
        self.args[0] = time;
        self.call_op(op::ADD_BUFF, j, ty);
        self.refresh();
    }
    fn call(&mut self, code: i32, a: i32) -> i32 {
        let r = self.call_op(op::CALL, code, a);
        self.refresh();
        r
    }
    fn call_with(&mut self, code: i32, io: &mut [i32]) -> i32 {
        self.args[..io.len()].copy_from_slice(io);
        let r = self.call_op(op::CALL_WITH, code, 0);
        io.copy_from_slice(&self.args[..io.len()]);
        self.refresh();
        r
    }
    fn try_call(&mut self, code: i32, io: &mut [i32]) -> Option<i32> {
        self.args[..io.len()].copy_from_slice(io);
        if (self.op)(op::CALL_WITH, code, 0, self.args.as_mut_ptr()) == THREW {
            return None;
        }
        let r = self.args[RESULT];
        self.refresh();
        Some(r)
    }
}

/// `size_of::<HitNpc>()`, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_npc_hit_layout() -> i32 {
    std::mem::size_of::<HitNpc>() as i32
}

/// True when `HitEffect` runs natively for NPC type `ty` (every branch it can reach is ported).
#[no_mangle]
pub extern "C" fn trs_npc_hit_covered(ty: i32) -> i32 {
    covered(ty) as i32
}

/// `NPC.HitEffect(hitDirection, dmg)` for the NPC in `ctx`. `flags` bit 0: run the ported parts whatever the type (the differential harness).
/// 0 when the native body ran, 1 for a bad argument, 2 when a host operation threw (the bridge rethrows), 3 for a panic, 4 when the type is
/// not covered (the managed body runs).
#[no_mangle]
pub extern "C" fn trs_npc_hit_effect(ctx: *const HitNpc, hit_direction: i32, dmg: f64, flags: i32, host: Option<HostOp>) -> i32 {
    let (Some(op), false) = (host, ctx.is_null()) else { return 1 };
    // SAFETY: the host passes its own snapshot for the duration of the call.
    let npc = unsafe { *ctx };
    let mut env = HostEnv::new(op, npc);
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hit_effect(&mut env, hit_direction, dmg, flags & 1 != 0))) {
        Ok(true) => 0,
        Ok(false) => 4,
        Err(p) if p.is::<Stop>() => 2,
        Err(_) => 3,
    }
}
