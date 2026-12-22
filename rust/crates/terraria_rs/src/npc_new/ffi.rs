//! The C ABI of `NPC.NewNPC` and `NPC.ReleaseNPC` (plan 72 10b-9g1). The host (C# `NpcNewBridge`) packs [`NewNpcCtx`] and passes one
//! operation callback `op(code, a, b, c, d)` (floats as their bits).
use super::*;

/// `op` codes of the host callback, in [`NewNpcEnv`]'s order.
pub mod op {
    pub const RAND_NEXT: i32 = 1;
    pub const FROM_NET_ID: i32 = 10;
    /// Bit 0 `SearchSpawnSlotsInReverse[a]`, bit 1 `CannotSpawnInSlot0[a]`.
    pub const SLOT_SETS: i32 = 11;
    pub const SLOT_ACTIVE: i32 = 12;
    pub const SLOT_PROTECTED: i32 = 13;
    pub const SLOT_REPLACEABLE: i32 = 14;
    pub const BEGIN_SLOT: i32 = 20;
    pub const SET_DEFAULTS: i32 = 21;
    pub const IS_LIKE_TOWN: i32 = 22;
    pub const GIVE_NEW_NAME: i32 = 23;
    pub const ROLL_PROFILE: i32 = 24;
    pub const SHIMMERED_TOWN: i32 = 25;
    pub const SET_VARIATION: i32 = 26;
    pub const SET_NEEDS_UNIQUE: i32 = 27;
    pub const SET_BOTTOM: i32 = 28;
    pub const SET_ACTIVE: i32 = 29;
    pub const SET_TIME_LEFT: i32 = 30;
    pub const NO_TILE_COLLIDE: i32 = 31;
    pub const SET_WET: i32 = 32;
    /// `Main.npc[a].ai[b] = bits c`.
    pub const SET_AI: i32 = 33;
    pub const SET_TARGET: i32 = 34;
    pub const SET_SPAWN_SYNC: i32 = 35;
    pub const ANNOUNCE_AWOKEN: i32 = 36;
    pub const ON_SPAWN: i32 = 37;
    pub const SEND_RELEASE: i32 = 40;
    pub const CATCHABLE: i32 = 41;
    pub const CAN_RELEASE: i32 = 42;
    pub const RELEASE_SOURCE: i32 = 43;
    pub const SET_RELEASE_OWNER: i32 = 44;
    pub const TARGET_CLOSEST: i32 = 45;
    pub const NET_UPDATE: i32 = 46;
    pub const PLAYER_DIRECTION: i32 = 47;
    pub const SET_FROM_STATUE: i32 = 48;
    pub const SET_DIRECTION: i32 = 49;
}

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, c: i32, d: i32) -> i32;

struct HostEnv(HostOp);

impl HostEnv {
    fn call(&self, code: i32, a: i32, b: i32, c: i32, d: i32) -> i32 {
        (self.0)(code, a, b, c, d)
    }
    fn do_(&self, code: i32, a: i32, b: i32) {
        self.call(code, a, b, 0, 0);
    }
    fn ask(&self, code: i32, a: i32) -> bool {
        self.call(code, a, 0, 0, 0) != 0
    }
}

impl NewNpcEnv for HostEnv {
    fn rand_next(&mut self, max: i32) -> i32 {
        self.call(op::RAND_NEXT, max, 0, 0, 0)
    }
    fn from_net_id(&mut self, t: i32) -> i32 {
        self.call(op::FROM_NET_ID, t, 0, 0, 0)
    }
    fn slot_sets(&mut self, t: i32) -> (bool, bool) {
        let v = self.call(op::SLOT_SETS, t, 0, 0, 0);
        (v & 1 != 0, v & 2 != 0)
    }
    fn slot_active(&mut self, i: i32) -> bool {
        self.ask(op::SLOT_ACTIVE, i)
    }
    fn slot_protected(&mut self, i: i32) -> i32 {
        self.call(op::SLOT_PROTECTED, i, 0, 0, 0)
    }
    fn slot_replaceable(&mut self, i: i32) -> bool {
        self.ask(op::SLOT_REPLACEABLE, i)
    }
    fn begin_slot(&mut self, slot: i32) {
        self.do_(op::BEGIN_SLOT, slot, 0);
    }
    fn set_defaults(&mut self, slot: i32, t: i32) {
        self.do_(op::SET_DEFAULTS, slot, t);
    }
    fn is_like_town_npc(&mut self, slot: i32) -> bool {
        self.ask(op::IS_LIKE_TOWN, slot)
    }
    fn give_new_name(&mut self, slot: i32, t: i32) {
        self.do_(op::GIVE_NEW_NAME, slot, t);
    }
    fn roll_profile(&mut self, slot: i32, t: i32) -> bool {
        self.call(op::ROLL_PROFILE, slot, t, 0, 0) != 0
    }
    fn shimmered_town_npc(&mut self, t: i32) -> bool {
        self.ask(op::SHIMMERED_TOWN, t)
    }
    fn set_variation(&mut self, slot: i32, v: i32) {
        self.do_(op::SET_VARIATION, slot, v);
    }
    fn set_needs_unique_info(&mut self, slot: i32) {
        self.do_(op::SET_NEEDS_UNIQUE, slot, 0);
    }
    fn set_bottom(&mut self, slot: i32, x: i32, y: i32) {
        self.call(op::SET_BOTTOM, slot, x, y, 0);
    }
    fn set_active(&mut self, slot: i32) {
        self.do_(op::SET_ACTIVE, slot, 0);
    }
    fn set_time_left(&mut self, slot: i32, v: i32) {
        self.do_(op::SET_TIME_LEFT, slot, v);
    }
    fn no_tile_collide(&mut self, slot: i32) -> bool {
        self.ask(op::NO_TILE_COLLIDE, slot)
    }
    fn set_wet_from_collision(&mut self, slot: i32) {
        self.do_(op::SET_WET, slot, 0);
    }
    fn set_ai(&mut self, slot: i32, k: i32, v: f32) {
        self.call(op::SET_AI, slot, k, v.to_bits() as i32, 0);
    }
    fn set_target(&mut self, slot: i32, t: i32) {
        self.do_(op::SET_TARGET, slot, t);
    }
    fn set_spawn_needs_syncing(&mut self, slot: i32) {
        self.do_(op::SET_SPAWN_SYNC, slot, 0);
    }
    fn announce_awoken(&mut self, slot: i32) {
        self.do_(op::ANNOUNCE_AWOKEN, slot, 0);
    }
    fn on_spawn(&mut self, slot: i32) {
        self.do_(op::ON_SPAWN, slot, 0);
    }
    fn send_release(&mut self, x: i32, y: i32, t: i32, style: i32) {
        self.call(op::SEND_RELEASE, x, y, t, style);
    }
    fn catchable(&mut self, t: i32) -> bool {
        self.ask(op::CATCHABLE, t)
    }
    fn can_release(&mut self, who: i32) -> bool {
        self.ask(op::CAN_RELEASE, who)
    }
    fn use_release_source(&mut self, who: i32) {
        self.do_(op::RELEASE_SOURCE, who, 0);
    }
    fn set_release_owner(&mut self, i: i32, who: i32) {
        self.do_(op::SET_RELEASE_OWNER, i, who);
    }
    fn target_closest(&mut self, i: i32) {
        self.do_(op::TARGET_CLOSEST, i, 0);
    }
    fn net_update(&mut self, i: i32) {
        self.do_(op::NET_UPDATE, i, 0);
    }
    fn player_direction(&mut self, who: i32) -> i32 {
        self.call(op::PLAYER_DIRECTION, who, 0, 0, 0)
    }
    fn set_from_statue(&mut self, i: i32) {
        self.do_(op::SET_FROM_STATUE, i, 0);
    }
    fn set_direction(&mut self, i: i32, d: i32) {
        self.do_(op::SET_DIRECTION, i, d);
    }
}

/// `size_of::<NewNpcCtx>()`, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_npc_new_layout() -> i32 {
    std::mem::size_of::<NewNpcCtx>() as i32
}

fn run(ctx: *const NewNpcCtx, host: Option<HostOp>, out: *mut i32, f: impl FnOnce(&NewNpcCtx, &mut HostEnv) -> i32) -> i32 {
    let (Some(host), false, false) = (host, ctx.is_null(), out.is_null()) else { return 1 };
    // SAFETY: the host passes its own context and result slot for the duration of the call.
    let c = unsafe { *ctx };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&c, &mut HostEnv(host)))) {
        Ok(v) => {
            // SAFETY: as above.
            unsafe { *out = v };
            0
        }
        Err(_) => 2,
    }
}

/// `NPC.NewNPC(source, x, y, ty, start, ai0, ai1, ai2, ai3, target)` (the source is the host's); the slot in `out`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_npc_new(ctx: *const NewNpcCtx, x: i32, y: i32, ty: i32, start: i32, ai0: f32, ai1: f32, ai2: f32, ai3: f32, target: i32, host: Option<HostOp>, out: *mut i32) -> i32 {
    run(ctx, host, out, |c, e| new_npc(c, e, &NewNpcArgs { x, y, ty, start, ai: [ai0, ai1, ai2, ai3], target }))
}

/// `NPC.ReleaseNPC(x, y, ty, style, who)`; the result in `out`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_npc_release(ctx: *const NewNpcCtx, x: i32, y: i32, ty: i32, style: i32, who: i32, host: Option<HostOp>, out: *mut i32) -> i32 {
    run(ctx, host, out, |c, e| release_npc(c, e, x, y, ty, style, who))
}
