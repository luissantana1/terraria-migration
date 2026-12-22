//! The C ABI of the projectile's visual bursts (plan 72 10b-9f part 2). The host (C# `ProjBurstBridge`) packs [`BurstCtx`] and passes
//! one operation callback `op(code, a, b, args)`: `args` is a block of 12 `i32` slots (floats as their bits) for the calls with many
//! arguments and for the `double` of `NextDouble`.
use super::*;

/// `op` codes of the host callback.
pub mod op {
    /// `Main.rand.Next(a)`.
    pub const RAND_NEXT: i32 = 1;
    /// `Main.rand.Next(a, b)`.
    pub const RAND_RANGE: i32 = 2;
    /// `Main.rand.NextDouble()`: the bits in `args[0]` (low) and `args[1]` (high).
    pub const RAND_DOUBLE: i32 = 3;
    /// `Dust.NewDust(new Vector2(args[0], args[1]), args[2], args[3], args[4], args[5], args[6], args[7], color args[8], args[9])`.
    pub const NEW_DUST: i32 = 10;
    /// `Main.dust[a]` field `b` (as [`field`]), as float bits.
    pub const DUST_GET: i32 = 11;
    /// `Main.dust[a]` field `b` = `args[0]` (float bits).
    pub const DUST_SET: i32 = 12;
    /// `Main.dust[a].noGravity = b != 0`.
    pub const DUST_NO_GRAVITY: i32 = 13;
    /// `Main.dust[a].color` = packed `b`.
    pub const DUST_COLOR: i32 = 14;
    /// `Dust.CloneDust(a)`: the clone's index.
    pub const CLONE_DUST: i32 = 15;
    /// `Gore.NewGore(new Vector2(args[0], args[1]), new Vector2(args[2], args[3]), args[4], args[5])`.
    pub const NEW_GORE: i32 = 20;
    /// `Main.gore[a]` field `b`, as float bits.
    pub const GORE_GET: i32 = 21;
    /// `Main.gore[a]` field `b` = `args[0]`.
    pub const GORE_SET: i32 = 22;
    /// `Framing.GetTileSafely(a, b)`: `type | active << 16`.
    pub const TILE_SAFELY: i32 = 30;
    /// Bits 0-2: `Main.tileSolid[a]`, `Main.tileSolidTop[a]`, `Main.tileFrameImportant[a]`.
    pub const TILE_SETS: i32 = 31;
    /// `WorldGen.KillTile_GetTileDustAmount(fail: true, Framing.GetTileSafely(a, b))`.
    pub const TILE_DUST_AMOUNT: i32 = 32;
    /// `WorldGen.KillTile_MakeTileDust(a, b, Framing.GetTileSafely(a, b))`.
    pub const MAKE_TILE_DUST: i32 = 33;
    /// `SoundEngine.PlaySound(SoundID.Item129, new Vector2(args[0], args[1]))`.
    pub const SOUND_ITEM129: i32 = 40;
    /// The hole-in-cup chat line for player `a`, `b` hits, projectile type `args[0]`.
    pub const CUP_TEXT: i32 = 41;
}

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, args: *mut i32) -> i32;

struct HostEnv {
    op: HostOp,
    args: [i32; 12],
}

impl HostEnv {
    fn call(&mut self, code: i32, a: i32, b: i32) -> i32 {
        (self.op)(code, a, b, self.args.as_mut_ptr())
    }
}

fn bits(f: f32) -> i32 {
    f.to_bits() as i32
}
fn float(i: i32) -> f32 {
    f32::from_bits(i as u32)
}

impl BurstEnv for HostEnv {
    fn rand_next(&mut self, max: i32) -> i32 {
        self.call(op::RAND_NEXT, max, 0)
    }
    fn rand_range(&mut self, min: i32, max: i32) -> i32 {
        self.call(op::RAND_RANGE, min, max)
    }
    fn rand_double(&mut self) -> f64 {
        self.call(op::RAND_DOUBLE, 0, 0);
        f64::from_bits(self.args[0] as u32 as u64 | (self.args[1] as u32 as u64) << 32)
    }
    fn new_dust(&mut self, x: f32, y: f32, w: i32, h: i32, ty: i32, sx: f32, sy: f32, alpha: i32, color: Color, scale: f32) -> i32 {
        self.args[..10].copy_from_slice(&[bits(x), bits(y), w, h, ty, bits(sx), bits(sy), alpha, color as i32, bits(scale)]);
        self.call(op::NEW_DUST, 0, 0)
    }
    fn dust_get(&mut self, i: i32, f: i32) -> f32 {
        float(self.call(op::DUST_GET, i, f))
    }
    fn dust_set(&mut self, i: i32, f: i32, v: f32) {
        self.args[0] = bits(v);
        self.call(op::DUST_SET, i, f);
    }
    fn dust_no_gravity(&mut self, i: i32, on: bool) {
        self.call(op::DUST_NO_GRAVITY, i, on as i32);
    }
    fn dust_color(&mut self, i: i32, c: Color) {
        self.call(op::DUST_COLOR, i, c as i32);
    }
    fn clone_dust(&mut self, i: i32) -> i32 {
        self.call(op::CLONE_DUST, i, 0)
    }
    fn new_gore(&mut self, x: f32, y: f32, vx: f32, vy: f32, ty: i32, scale: f32) -> i32 {
        self.args[..6].copy_from_slice(&[bits(x), bits(y), bits(vx), bits(vy), ty, bits(scale)]);
        self.call(op::NEW_GORE, 0, 0)
    }
    fn gore_get(&mut self, i: i32, f: i32) -> f32 {
        float(self.call(op::GORE_GET, i, f))
    }
    fn gore_set(&mut self, i: i32, f: i32, v: f32) {
        self.args[0] = bits(v);
        self.call(op::GORE_SET, i, f);
    }
    fn tile_safely(&mut self, i: i32, j: i32) -> (bool, i32) {
        let v = self.call(op::TILE_SAFELY, i, j);
        (v & 1 << 16 != 0, v & 0xffff)
    }
    fn tile_sets(&mut self, t: i32) -> (bool, bool, bool) {
        let v = self.call(op::TILE_SETS, t, 0);
        (v & 1 != 0, v & 2 != 0, v & 4 != 0)
    }
    fn tile_dust_amount(&mut self, i: i32, j: i32) -> i32 {
        self.call(op::TILE_DUST_AMOUNT, i, j)
    }
    fn make_tile_dust(&mut self, i: i32, j: i32) -> i32 {
        self.call(op::MAKE_TILE_DUST, i, j)
    }
    fn sound_item129(&mut self, x: f32, y: f32) {
        self.args[0] = bits(x);
        self.args[1] = bits(y);
        self.call(op::SOUND_ITEM129, 0, 0);
    }
    fn cup_text(&mut self, plr: i32, hits: i32, projid: i32) {
        self.args[0] = projid;
        self.call(op::CUP_TEXT, plr, hits);
    }
}

/// `size_of::<BurstCtx>()`, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_proj_burst_layout() -> i32 {
    std::mem::size_of::<BurstCtx>() as i32
}

fn run(ctx: *const BurstCtx, host: Option<HostOp>, f: impl FnOnce(&BurstCtx, &mut HostEnv)) -> i32 {
    let (Some(op), false) = (host, ctx.is_null()) else { return 1 };
    // SAFETY: the host passes its own context for the duration of the call.
    let c = unsafe { *ctx };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&c, &mut HostEnv { op, args: [0; 12] }))) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

/// `Projectile.AI_147_Explosion()`. 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_proj_ai_147_explosion(ctx: *const BurstCtx, host: Option<HostOp>) -> i32 {
    run(ctx, host, ai_147_explosion)
}

/// `Projectile.CreateGroundExplosion(maxSpread, fluff, distFluff, layerStart, layerEnd, layerJump)`.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn trs_proj_ground_explosion(ctx: *const BurstCtx, max_spread: f32, fluff: i32, dist_fluff: i32, layer_start: i32, layer_end: i32, layer_jump: i32, host: Option<HostOp>) -> i32 {
    run(ctx, host, |c, e| create_ground_explosion(c, e, max_spread, fluff, dist_fluff, layer_start, layer_end, layer_jump))
}

/// `Projectile.DoRainbowCrystalStaffExplosion()`; `max_dust_to_draw` is `Main.maxDustToDraw`.
#[no_mangle]
pub extern "C" fn trs_proj_rainbow_explosion(ctx: *const BurstCtx, max_dust_to_draw: i32, host: Option<HostOp>) -> i32 {
    run(ctx, host, |c, e| rainbow_crystal_explosion(c, e, max_dust_to_draw))
}

/// `GolfHelper.ContactListener.EmitGolfballExplosion(new Vector2(cx, cy))`.
#[no_mangle]
pub extern "C" fn trs_golf_explosion(cx: f32, cy: f32, host: Option<HostOp>) -> i32 {
    let ctx = BurstCtx::default();
    run(&ctx, host, |_, e| golf_explosion(e, cx, cy))
}

/// `GolfHelper.ContactListener.PutBallInCup_TextAndEffects(new Point(hx, hy), plr, hits, projid)`.
#[no_mangle]
pub extern "C" fn trs_golf_cup_text_and_effects(hx: i32, hy: i32, plr: i32, hits: i32, projid: i32, host: Option<HostOp>) -> i32 {
    let ctx = BurstCtx::default();
    run(&ctx, host, |_, e| put_ball_in_cup_text_and_effects(e, hx, hy, plr, hits, projid))
}
