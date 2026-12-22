using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-9g2: the golf pieces left after projectile ABI 27 run natively (`terraria_rs` `golf_tee`): `Player.TryPlacingAGolfBallNearANearbyTee`
// with `GetPreferredGolfBallToUse`, and `GolfHelper.IsPlayerHoldingClub`. The reach box, `Framing.GetTileSafely`, the projectile and item reads,
// `Projectile.Kill` and `Projectile.NewProjectile` are managed calls made in place through the host callback (`Op`). The rewriter mode
// `golf-native` hooks both methods (and the hole-in-cup text and burst, which run in `ProjBurstBridge`); with RUST_LIVE off, or when the
// library or the layout check fails, the managed bodies run unchanged.
[StructLayout(LayoutKind.Sequential)]
internal struct GolfTeeCtx
{
	public int MaxTilesX, MaxTilesY;
	public float ScreenX, ScreenY;
	public int MouseX, MouseY, ScreenHeight;
	public float GravDir;
	public int MaxProjectiles;
}

internal static unsafe class GolfTeeBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int* args);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_golf_tee_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_golf_try_place_ball(GolfTeeCtx* ctx, float px, float py, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_golf_is_holding_club(int held);

	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	internal static long CallsTee, CallsClub;
	private static Player _player;
	private static Exception _pending;

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_golf_tee_layout();
				if (size != Marshal.SizeOf<GolfTeeCtx>()) { Console.WriteLine("[GOLF] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<GolfTeeCtx>() + "); stays managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[GOLF] TryPlacingAGolfBallNearANearbyTee, IsPlayerHoldingClub and the hole-in-cup effects run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[GOLF] native golf pieces unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static int ItemCode(Item item) => item.IsAir ? -1 : item.shoot;

	private static int Op(int op, int a, int b, int* args)
	{
		if (_pending != null) return 0;
		try
		{
			switch (op)
			{
			case 1: TileReachCheckSettings.Simple.GetTileRegion(_player, out int lx, out int ly, out int hx, out int hy); args[0] = lx; args[1] = ly; args[2] = hx; args[3] = hy; return 0;
			case 2: { Tile t = Framing.GetTileSafely(a, b); return t.type | (t.active() ? 1 << 16 : 0); }
			case 3: return ProjectileID.Sets.IsAGolfBall[Main.projectile[a].type] && Main.projectile[a].owner == _player.whoAmI ? 1 : 0;
			case 4: Main.projectile[a].Kill(); return 0;
			case 5: return ProjectileID.Sets.IsAGolfBall[a] ? 1 : 0;
			case 6: return ItemCode(_player.inventory[_player.selectedItem]);
			case 7: return _player.IsItemSlotUnlockedAndUsable(a) ? 1 : 0;
			case 8: return ItemCode(_player.GetEffectiveArmor(a));
			case 9: return ItemCode(_player.inventory[a]);
			case 10:
			{
				int x = args[0], y = args[1];
				Projectile.NewProjectile(_player.GetProjectileSource_TileInteraction(a, b), *(float*)&x, *(float*)&y, 0f, 0f, args[2], 0, 0f, _player.whoAmI, 0f, -1f);
				return 0;
			}
			default: return 0;
			}
		}
		catch (Exception e)
		{
			_pending = e;
			return 0;
		}
	}

	public static bool TryPlaceBall(Player p, Vector2 place, out bool result)
	{
		GolfTeeCtx c = new GolfTeeCtx
		{
			MaxTilesX = Main.maxTilesX, MaxTilesY = Main.maxTilesY, ScreenX = Main.screenPosition.X, ScreenY = Main.screenPosition.Y,
			MouseX = Main.mouseX, MouseY = Main.mouseY, ScreenHeight = Main.screenHeight, GravDir = p.gravDir, MaxProjectiles = Main.maxProjectiles,
		};
		Player sp = _player; Exception se = _pending;
		_player = p; _pending = null;
		int r;
		Exception pending;
		try
		{
			r = trs_golf_try_place_ball(&c, place.X, place.Y, _opPtr);
			pending = _pending;
		}
		finally
		{
			_player = sp; _pending = se;
		}
		CallsTee++;
		if (pending != null) throw new InvalidOperationException("native golf tee placement: a managed call threw", pending);
		result = r == 1;
		if (r < 0) { Console.WriteLine("[GOLF] native tee placement failed (" + r + ")"); if (r == -3) { _ready = 0; return true; } return false; }
		return true;
	}

	public static bool IsHoldingClub(Player player)
	{
		CallsClub++;
		return trs_golf_is_holding_club(player == null || player.HeldItem == null ? -1 : player.HeldItem.type) != 0;
	}
}
