//! The C ABI of the projectile's hits on players (plan 72 10b-9e). The host (C# `ProjStatusBridge`) packs [`StatusCtx`] or
//! [`SelfHurtCtx`] and passes one operation callback for the shared random stream and the managed calls.
use super::*;

/// `op` codes of the host callback.
pub mod op {
    /// `Main.rand.Next(a)`.
    pub const RAND_NEXT: i32 = 1;
    /// `Main.rand.Next(a, b)`.
    pub const RAND_RANGE: i32 = 2;
    /// `Main.rand.NextFloat()`, as the bits of the `float`.
    pub const RAND_FLOAT: i32 = 3;
    /// The target's `frozen` (1 or 0).
    pub const FROZEN: i32 = 4;
    /// `target.AddBuff(a, b)`.
    pub const ADD_BUFF: i32 = 5;
    /// `CanHitWithMeleeWeapon(Main.LocalPlayer)` (1 or 0).
    pub const CAN_HIT_MELEE: i32 = 6;
    /// `Colliding(Hitbox, Main.LocalPlayer.Hitbox)` (1 or 0).
    pub const COLLIDING: i32 = 7;
    /// The projectile's `direction = a`.
    pub const SET_DIRECTION: i32 = 8;
    /// The arguments of the next [`HURT`]: `a` the death reason's player index, `b` bit 0 direction is 1 (else -1), bit 1 pvp,
    /// bit 2 dodgeable.
    pub const HURT_ARGS: i32 = 9;
    /// `Main.LocalPlayer.Hurt(PlayerDeathReason.ByProjectile(index, whoAmI), a, direction, pvp, quiet: false, Crit: false, -1,
    /// dodgeable) > 0.0` (1 or 0), with the arguments of the last [`HURT_ARGS`].
    pub const HURT: i32 = 10;
    /// `Main.LocalPlayer.dead` (1 or 0).
    pub const LOCAL_DEAD: i32 = 11;
    /// `StatusPlayer(Main.LocalPlayer)`.
    pub const STATUS_PLAYER: i32 = 12;
    /// `Main.LocalPlayer.trapDebuffSource = true`.
    pub const TRAP_SOURCE: i32 = 13;
    /// `AchievementsHelper.HandleSpecialEvent(Main.LocalPlayer, 4)`.
    pub const ACHIEVEMENT_TRAP_DEATH: i32 = 14;
}

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32) -> i32;

struct HostEnv(HostOp);

impl StatusEnv for HostEnv {
    fn rand_next(&mut self, max: i32) -> i32 {
        (self.0)(op::RAND_NEXT, max, 0)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        (self.0)(op::RAND_RANGE, min, max)
    }
    fn frozen(&mut self) -> bool {
        (self.0)(op::FROZEN, 0, 0) != 0
    }
    fn add_buff(&mut self, buff: i32, time: i32) {
        (self.0)(op::ADD_BUFF, buff, time);
    }
}

impl SelfHurtEnv for HostEnv {
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        (self.0)(op::RAND_RANGE, min, max)
    }
    fn rand_float(&mut self) -> f32 {
        f32::from_bits((self.0)(op::RAND_FLOAT, 0, 0) as u32)
    }
    fn can_hit_with_melee_weapon(&mut self) -> bool {
        (self.0)(op::CAN_HIT_MELEE, 0, 0) != 0
    }
    fn colliding(&mut self) -> bool {
        (self.0)(op::COLLIDING, 0, 0) != 0
    }
    fn set_direction(&mut self, dir: i32) {
        (self.0)(op::SET_DIRECTION, dir, 0);
    }
    fn hurt(&mut self, player_index: i32, damage: i32, direction: i32, pvp: bool, dodgeable: bool) -> bool {
        let bits = (direction == 1) as i32 | (pvp as i32) << 1 | (dodgeable as i32) << 2;
        (self.0)(op::HURT_ARGS, player_index, bits);
        (self.0)(op::HURT, damage, 0) != 0
    }
    fn local_dead(&mut self) -> bool {
        (self.0)(op::LOCAL_DEAD, 0, 0) != 0
    }
    fn status_player(&mut self) {
        (self.0)(op::STATUS_PLAYER, 0, 0);
    }
    fn set_trap_debuff_source(&mut self) {
        (self.0)(op::TRAP_SOURCE, 0, 0);
    }
    fn achievement_trap_death(&mut self) {
        (self.0)(op::ACHIEVEMENT_TRAP_DEATH, 0, 0);
    }
}

/// The sizes of [`StatusCtx`] and [`SelfHurtCtx`], for the host's layout check: `status | self_hurt << 16`.
#[no_mangle]
pub extern "C" fn trs_proj_status_layout() -> i32 {
    std::mem::size_of::<StatusCtx>() as i32 | (std::mem::size_of::<SelfHurtCtx>() as i32) << 16
}

fn run(f: impl FnOnce()) -> i32 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

/// `Projectile.StatusPlayer(player)`. 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_proj_status_player(ctx: *const StatusCtx, host: Option<HostOp>) -> i32 {
    let (Some(host), false) = (host, ctx.is_null()) else { return 1 };
    // SAFETY: the host passes its own context for the duration of the call.
    let c = unsafe { *ctx };
    run(|| status_player(&c, &mut HostEnv(host)))
}

/// `Projectile.StatusPvP(i)`. 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_proj_status_pvp(ctx: *const StatusCtx, host: Option<HostOp>) -> i32 {
    let (Some(host), false) = (host, ctx.is_null()) else { return 1 };
    // SAFETY: as above.
    let c = unsafe { *ctx };
    run(|| status_pvp(&c, &mut HostEnv(host)))
}

/// `Projectile.SelfHurtPlayers()`. 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_proj_self_hurt(ctx: *const SelfHurtCtx, host: Option<HostOp>) -> i32 {
    let (Some(host), false) = (host, ctx.is_null()) else { return 1 };
    // SAFETY: as above.
    let c = unsafe { *ctx };
    run(|| self_hurt_players(&c, &mut HostEnv(host)))
}
