using System;
using System.Runtime.InteropServices;
using Terraria.DataStructures;
using Terraria.GameContent.Achievements;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-9e: the projectile's hits on players run natively (`terraria_rs` `proj_status`): `Projectile.StatusPlayer`,
// `Projectile.StatusPvP` (with `ApplyBuffTo`) and `Projectile.SelfHurtPlayers` (with `Main.DamageVar` and `IsDamageDodgeable`). The
// random stream is the shared `Main.rand`, drawn through the host callback (`Op`), so the single stream and its order hold;
// `AddBuff`, `Colliding`, `CanHitWithMeleeWeapon`, `Hurt`, the direction write, the trap source and the achievement are managed calls
// made in place. The rewriter mode `proj-status-native` makes the first statement of each method
// `if (ProjStatusBridge.Live && ProjStatusBridge.<Method>(this, ...)) return;`; with RUST_LIVE off, or when the library or the layout
// check fails, the managed body runs unchanged. The calls nest (`SelfHurtPlayers` calls `StatusPlayer`), so the per-call state is saved
// and restored around each native call.
[StructLayout(LayoutKind.Sequential)]
internal struct ProjStatusCtx
{
	public int Type;
	public uint Flags;
	public int OwnerMeleeEnchant;
}

[StructLayout(LayoutKind.Sequential)]
internal struct ProjSelfHurtCtx
{
	public uint Flags;
	public int Type, Damage, FixedSelfDamage, Owner, Ai0Int;
	public float LocalCenterX, CenterX, LocalLuck;
}

internal static unsafe class ProjStatusBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_status_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_status_player(ProjStatusCtx* ctx, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_status_pvp(ProjStatusCtx* ctx, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_proj_self_hurt(ProjSelfHurtCtx* ctx, IntPtr host);

	// Status flags (proj_status::flag).
	private const uint F_HOSTILE = 1, F_TRAP = 2, F_MELEE = 4, F_RANGED = 8, F_WHIP = 16, F_NO_ENCH = 32, F_EXPERT = 64, F_REMIX = 128,
		F_CREATIVE_GOD = 256, F_DEAD_MANS = 512, F_OWNER_FROST = 1024, F_OWNER_MAGMA = 2048;
	// Self-hurt flags (proj_status::hurt_flag).
	private const uint H_ACTIVE = 1, H_DEAD = 2, H_IMMUNE = 4, H_OWNER_HIT_CHECK = 8, H_FIXED = 16, H_DEAD_MANS = 32, H_TRAP = 64,
		H_HOSTILE = 128, H_GRAVESTONE = 256, H_NO_DAMAGE_VAR = 512;

	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	internal static long CallsPlayer, CallsPvP, CallsSelfHurt;

	// The current call (saved and restored around each native call, since they nest).
	private static Projectile _proj;
	private static Player _target;
	private static int _hurtIndex, _hurtBits;
	private static Exception _pending;

	/// True when the three methods run natively: RUST_LIVE=1, the library loads and the layout agrees.
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int sizes = trs_proj_status_layout();
				int want = Marshal.SizeOf<ProjStatusCtx>() | Marshal.SizeOf<ProjSelfHurtCtx>() << 16;
				if (sizes != want) { Console.WriteLine("[PROJ-STATUS] layout mismatch (native " + sizes + ", managed " + want + "); the hits on players stay managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[PROJ-STATUS] Projectile.StatusPlayer, StatusPvP and SelfHurtPlayers run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[PROJ-STATUS] native hits on players unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int a, int b)
	{
		try
		{
			return Op2(op, a, b);
		}
		catch (Exception e)
		{
			// A managed exception must not cross the native frames: answer 0 and rethrow once the native call has returned.
			_pending ??= e;
			return 0;
		}
	}

	private static int Op2(int op, int a, int b)
	{
		switch (op)
		{
		case 1: return Main.rand.Next(a);
		case 2: return Main.rand.Next(a, b);
		case 3: { float f = Main.rand.NextFloat(); return *(int*)&f; }
		case 4: return _target.frozen ? 1 : 0;
		case 5: _target.AddBuff(a, b); return 0;
		case 6: return _proj.CanHitWithMeleeWeapon(Main.LocalPlayer) ? 1 : 0;
		case 7: return _proj.Colliding(_proj.Hitbox, Main.LocalPlayer.Hitbox) ? 1 : 0;
		case 8: _proj.direction = a; return 0;
		case 9: _hurtIndex = a; _hurtBits = b; return 0;
		case 10:
		{
			PlayerDeathReason damageSource = PlayerDeathReason.ByProjectile(_hurtIndex, _proj.whoAmI);
			return Main.LocalPlayer.Hurt(damageSource, a, (_hurtBits & 1) != 0 ? 1 : -1, (_hurtBits & 2) != 0, quiet: false, Crit: false, -1, (_hurtBits & 4) != 0) > 0.0 ? 1 : 0;
		}
		case 11: return Main.LocalPlayer.dead ? 1 : 0;
		case 12: _proj.StatusPlayer(Main.LocalPlayer); return 0;
		case 13: Main.LocalPlayer.trapDebuffSource = true; return 0;
		case 14: AchievementsHelper.HandleSpecialEvent(Main.LocalPlayer, 4); return 0;
		default: return 0;
		}
	}

	private static ProjStatusCtx Pack(Projectile proj, Player target)
	{
		Player owner = Main.player[proj.owner];
		uint f = 0;
		if (proj.hostile) f |= F_HOSTILE;
		if (proj.trap) f |= F_TRAP;
		if (proj.melee) f |= F_MELEE;
		if (proj.ranged) f |= F_RANGED;
		if (ProjectileID.Sets.IsAWhip[proj.type]) f |= F_WHIP;
		if (proj.noEnchantments) f |= F_NO_ENCH;
		if (Main.expertMode) f |= F_EXPERT;
		if (Main.remixWorld) f |= F_REMIX;
		if (target.creativeGodMode) f |= F_CREATIVE_GOD;
		if (target.deadMansSweater) f |= F_DEAD_MANS;
		if (owner.frostBurn) f |= F_OWNER_FROST;
		if (owner.magmaStone) f |= F_OWNER_MAGMA;
		return new ProjStatusCtx { Type = proj.type, Flags = f, OwnerMeleeEnchant = owner.meleeEnchant };
	}

	// Runs one native call with this call's state, restores the outer call's state, rethrows a host exception. False (managed body runs)
	// only when the native side refused the call before it began.
	private static bool Run(Projectile proj, Player target, void* ctx, int kind)
	{
		Projectile sp = _proj; Player st = _target; int si = _hurtIndex, sb = _hurtBits; Exception se = _pending;
		_proj = proj; _target = target; _pending = null;
		int status;
		Exception pending;
		try
		{
			status = kind == 0 ? trs_proj_status_player((ProjStatusCtx*)ctx, _opPtr)
				: kind == 1 ? trs_proj_status_pvp((ProjStatusCtx*)ctx, _opPtr)
				: trs_proj_self_hurt((ProjSelfHurtCtx*)ctx, _opPtr);
			pending = _pending;
		}
		finally
		{
			_proj = sp; _target = st; _hurtIndex = si; _hurtBits = sb; _pending = se;
		}
		if (pending != null) throw new InvalidOperationException("native projectile hit on a player: a managed call threw", pending);
		if (status == 1) { Console.WriteLine("[PROJ-STATUS] native call refused (kind " + kind + "); managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[PROJ-STATUS] native call failed (kind " + kind + ", status " + status + "); stays managed from now on"); _ready = 0; return true; }
		return true;
	}

	/// The `StatusPlayer(player)` hook: true when the native body ran.
	public static bool StatusPlayer(Projectile proj, Player player)
	{
		ProjStatusCtx c = Pack(proj, player);
		CallsPlayer++;
		return Run(proj, player, &c, 0);
	}

	/// The `StatusPvP(i)` hook: true when the native body ran.
	public static bool StatusPvP(Projectile proj, int i)
	{
		Player player = Main.player[i];
		ProjStatusCtx c = Pack(proj, player);
		CallsPvP++;
		return Run(proj, player, &c, 1);
	}

	/// The `SelfHurtPlayers()` hook: true when the native body ran.
	public static bool SelfHurtPlayers(Projectile proj)
	{
		Player lp = Main.LocalPlayer;
		uint f = 0;
		if (lp.active) f |= H_ACTIVE;
		if (lp.dead) f |= H_DEAD;
		if (lp.immune) f |= H_IMMUNE;
		if (proj.ownerHitCheck) f |= H_OWNER_HIT_CHECK;
		int? fixedDamage = ProjectileID.Sets.FixedSelfDamageForPlayers[proj.type];
		if (fixedDamage.HasValue) f |= H_FIXED;
		if (lp.deadMansSweater) f |= H_DEAD_MANS;
		if (proj.trap) f |= H_TRAP;
		if (proj.hostile) f |= H_HOSTILE;
		if (ProjectileID.Sets.IsAGravestone[proj.type]) f |= H_GRAVESTONE;
		if (global::Terraria.Testing.DebugOptions.NoDamageVar) f |= H_NO_DAMAGE_VAR;
		ProjSelfHurtCtx c = new ProjSelfHurtCtx
		{
			Flags = f, Type = proj.type, Damage = proj.damage, FixedSelfDamage = fixedDamage ?? 0, Owner = proj.owner, Ai0Int = (int)proj.ai[0],
			LocalCenterX = lp.Center.X, CenterX = proj.Center.X, LocalLuck = lp.luck,
		};
		CallsSelfHurt++;
		return Run(proj, lp, &c, 2);
	}
}
