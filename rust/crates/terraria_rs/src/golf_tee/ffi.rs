//! The C ABI of the golf tee placement and the club check (plan 72 10b-9g2). The host (C# `GolfTeeBridge`) packs [`TeeCtx`] and passes one
//! operation callback `op(code, a, b, args)` (a 4-slot block for the results with several values and the spawn's floats).
use super::*;

pub mod op {
    /// `GetTileRegion`: LX, LY, HX, HY in `args[0..4]`.
    pub const TILE_REGION: i32 = 1;
    /// `Framing.GetTileSafely(a, b)`: `type | active << 16`.
    pub const TILE_SAFELY: i32 = 2;
    pub const OWNED_GOLF_BALL: i32 = 3;
    pub const KILL_PROJECTILE: i32 = 4;
    pub const IS_GOLF_BALL: i32 = 5;
    /// `inventory[selectedItem]`: `shoot`, or -1 when `IsAir`.
    pub const SELECTED_ITEM: i32 = 6;
    pub const SLOT_USABLE: i32 = 7;
    /// `GetEffectiveArmor(a)`: as [`SELECTED_ITEM`].
    pub const EFFECTIVE_ARMOR: i32 = 8;
    /// `inventory[a]`: as [`SELECTED_ITEM`].
    pub const INVENTORY: i32 = 9;
    /// The ball at tile (`a`, `b`): `args[0]`, `args[1]` the position bits, `args[2]` the type.
    pub const NEW_BALL: i32 = 10;
}

pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, args: *mut i32) -> i32;

struct HostEnv {
    op: HostOp,
    args: [i32; 4],
}

impl HostEnv {
    fn call(&mut self, code: i32, a: i32, b: i32) -> i32 {
        (self.op)(code, a, b, self.args.as_mut_ptr())
    }
    fn item(&mut self, code: i32, a: i32) -> SlotItem {
        let v = self.call(code, a, 0);
        (v < 0, v.max(0))
    }
}

impl TeeEnv for HostEnv {
    fn tile_region(&mut self) -> (i32, i32, i32, i32) {
        self.call(op::TILE_REGION, 0, 0);
        (self.args[0], self.args[1], self.args[2], self.args[3])
    }
    fn tile_safely(&mut self, x: i32, y: i32) -> (bool, i32) {
        let v = self.call(op::TILE_SAFELY, x, y);
        (v & 1 << 16 != 0, v & 0xffff)
    }
    fn owned_golf_ball(&mut self, i: i32) -> bool {
        self.call(op::OWNED_GOLF_BALL, i, 0) != 0
    }
    fn kill_projectile(&mut self, i: i32) {
        self.call(op::KILL_PROJECTILE, i, 0);
    }
    fn is_golf_ball(&mut self, t: i32) -> bool {
        self.call(op::IS_GOLF_BALL, t, 0) != 0
    }
    fn selected_item(&mut self) -> SlotItem {
        self.item(op::SELECTED_ITEM, 0)
    }
    fn slot_usable(&mut self, slot: i32) -> bool {
        self.call(op::SLOT_USABLE, slot, 0) != 0
    }
    fn effective_armor(&mut self, slot: i32) -> SlotItem {
        self.item(op::EFFECTIVE_ARMOR, slot)
    }
    fn inventory(&mut self, i: i32) -> SlotItem {
        self.item(op::INVENTORY, i)
    }
    fn new_ball(&mut self, tx: i32, ty: i32, x: f32, y: f32, proj: i32) {
        self.args[0] = x.to_bits() as i32;
        self.args[1] = y.to_bits() as i32;
        self.args[2] = proj;
        self.call(op::NEW_BALL, tx, ty);
    }
}

#[no_mangle]
pub extern "C" fn trs_golf_tee_layout() -> i32 {
    std::mem::size_of::<TeeCtx>() as i32
}

/// `Player.TryPlacingAGolfBallNearANearbyTee(new Vector2(px, py))`: 1 or 0; -2 for a bad argument, -3 for a panic.
#[no_mangle]
pub extern "C" fn trs_golf_try_place_ball(ctx: *const TeeCtx, px: f32, py: f32, host: Option<HostOp>) -> i32 {
    let (Some(op), false) = (host, ctx.is_null()) else { return -2 };
    // SAFETY: the host passes its own context for the duration of the call.
    let c = unsafe { *ctx };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| try_place_ball_near_tee(&c, &mut HostEnv { op, args: [0; 4] }, px, py) as i32)).unwrap_or(-3)
}

/// `GolfHelper.IsPlayerHoldingClub(player)`: `held` is the held item type, or -1 when the player or the held item is null.
#[no_mangle]
pub extern "C" fn trs_golf_is_holding_club(held: i32) -> i32 {
    is_holding_club((held >= 0).then_some(held)) as i32
}
