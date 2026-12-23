//! The C ABI of the native NPC per-tick effects (plan 72 10b-10c, 10b-10d). The host (C# `NpcVfxBridge`) passes the two snapshots, the method and
//! the operation callback of the HitEffect frame (`npc_hit::ffi`).
use super::*;
use crate::npc_hit::ffi::{HostEnv, HostOp, Stop};

/// `size_of::<HitNpc>() << 16 | size_of::<VfxCtx>()`, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_npc_vfx_layout() -> i32 {
    (std::mem::size_of::<HitNpc>() << 16 | std::mem::size_of::<VfxCtx>()) as i32
}

/// Runs one [`method`] for the NPC in `npc` and `ctx`: 0 when it ran, 1 for a bad argument, 2 when a host operation threw (the bridge rethrows),
/// 3 for a panic.
#[no_mangle]
pub extern "C" fn trs_npc_vfx(which: i32, npc: *const HitNpc, ctx: *const VfxCtx, host: Option<HostOp>) -> i32 {
    let (Some(op), false, false) = (host, npc.is_null(), ctx.is_null()) else { return 1 };
    // SAFETY: the host passes its own snapshots for the duration of the call.
    let (npc, x) = unsafe { (*npc, *ctx) };
    let mut env = HostEnv::new(op, npc);
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&mut env, &x, which))) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(p) if p.is::<Stop>() => 2,
        Err(_) => 3,
    }
}
