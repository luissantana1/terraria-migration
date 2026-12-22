using System;
using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.ObjectData;

namespace Terraria.PortDiag;

// Plan 72, 10b-9h2e: the last small methods behind the player services run natively (`terraria_rs` `player_misc`): `Player.ChangeDir`,
// `RemoveAllGrapplingHooks`, `PlayerNoSpaceTeleport`, `QuickMinecart`, `QuickMinecartSnap` (with `Collision.GetTilesIn`), `WorldGen.IsRope` (both
// overloads, with `GetRopeEnds`), `Mount.CanMount`, `Mount.TryDismountWithResult`, `NPC.BigMimicSummonCheck` and `Projectile.GasTrapCheck`. The
// player stays managed: field reads and writes go through `PlayerVisualFields` (ids generated with the Rust side by tools/gen-player-visuals.py);
// tiles, chests, collision, teleport, spawns and network sends are managed calls made in place. The rewriter mode `player-misc-native` hooks the
// methods under `Live`. With RUST_LIVE off, or when the library fails, the managed code runs unchanged. A host exception stops the native side at
// once and is rethrown as it was.
internal static unsafe class PlayerMiscBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int c, int* args);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_player_misc(int e, int a, int b, int c, IntPtr host, int* result);

	private const int THREW = int.MinValue;
	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	internal static long Calls;
	private static Player _p;
	private static Mount _m;
	private static Vector2 _found;
	private static Exception _pending;
	private static FieldInfo _failedNoSpace, _mounts;
	private static MethodInfo _launchHook;

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				_failedNoSpace = typeof(Player).GetField("FailedNoSpaceCount", BindingFlags.Instance | BindingFlags.NonPublic);
				_mounts = typeof(Mount).GetField("mounts", BindingFlags.Static | BindingFlags.NonPublic);
				_launchHook = typeof(Player).GetMethod("LaunchMinecartHook", BindingFlags.Instance | BindingFlags.NonPublic);
				if (_failedNoSpace == null || _mounts == null || _launchHook == null) throw new MissingMemberException("Player/Mount private members");
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				int* r = stackalloc int[3];
				if (trs_player_misc(-1, 0, 0, 0, _opPtr, r) != 1) throw new InvalidOperationException("player_misc entry check");
				_ready = 1;
				Console.WriteLine("[PLAYER-MISC] ChangeDir, RemoveAllGrapplingHooks, PlayerNoSpaceTeleport, QuickMinecart(Snap), IsRope, CanMount, TryDismountWithResult, BigMimicSummonCheck and GasTrapCheck run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[PLAYER-MISC] native player helpers unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static float F(int bits) => *(float*)&bits;
	private static int Bits(float f) => *(int*)&f;
	private static int TileWord(Tile t) => t.type | (t.active() ? 1 << 16 : 0);

	private static int Op(int op, int a, int b, int c, int* args)
	{
		try
		{
			Player p = _p;
			switch (op)
			{
			case 1: return PlayerVisualFields.Get(p, p, a, b);
			case 2: PlayerVisualFields.Set(p, a, b, c); return 0;
			case 3: { Tile t = Main.tile[a, b]; return t == null ? -1 : TileWord(t); }
			case 4: return TileWord(Main.tile[a, b]);
			case 5: { Tile t = Main.tile[a, b]; return (ushort)t.frameX | ((ushort)t.frameY << 16); }
			case 6: return Collision.SolidCollision(new Vector2(F(args[0]), F(args[1])), a, b) ? 1 : 0;
			case 7: p.ClearGrapplingBlacklist(); return 0;
			case 8: { Projectile q = Main.projectile[a]; return q.active && q.owner == p.whoAmI && q.aiStyle == 7 ? 1 : 0; }
			case 9: Main.projectile[a].Kill(); return 0;
			case 10: _failedNoSpace.SetValue(p, 0); return 0;
			case 11: return TeleportHelpers.FindClosestTeleportSpotNoSpace(p, out _found) ? 1 : 0;
			case 12: p.Teleport(_found, 11); return 0;
			case 13:
				RemoteClient.CheckSection(p.whoAmI, _found);
				NetMessage.SendData(65, -1, -1, null, 0, p.whoAmI, _found.X, _found.Y, 11, Utils.ToInt(value: false));
				return 0;
			case 14: p.Shellphone_Spawn(); return 0;
			case 15:
			{
				TileReachCheckSettings.Simple.GetTileRegion(p, out var LX, out var LY, out var HX, out var HY);
				args[0] = LX; args[1] = LY; args[2] = HX; args[3] = HY;
				return 0;
			}
			case 16: return TileWord(Framing.GetTileSafely(a, b));
			case 17: return Collision.CanHitLine(p.Center, 0, 0, new Vector2(F(args[0]), F(args[1])), 0, 0) ? 1 : 0;
			case 18: _launchHook.Invoke(p, new object[] { a, b }); return 0;
			case 19: return ((Mount.MountData[])_mounts.GetValue(null))[a].heightBoost;
			case 20:
			{
				Mount.MountDelegatesData.OverrideSizeMethod playerSize = ((Mount.MountData[])_mounts.GetValue(null))[a].delegations.PlayerSize;
				if (playerSize != null && playerSize(p, out var size) && size.HasValue) { args[0] = Bits(size.Value.X); args[1] = Bits(size.Value.Y); return 1; }
				return 0;
			}
			case 21: return p.CanFitInSpaceWithSize(new Vector2(F(args[0]), F(args[1]))) ? 1 : 0;
			case 22: return Collision.WetCollision(new Vector2(F(args[0]), F(args[1])), a, b) ? 1 : 0;
			case 23: return (int)_m.CanDismountWithResult(p);
			case 24: _m.Dismount(p); return 0;
			case 30: return Chest.FindChest(a, b);
			case 31: { Chest ch = Main.chest[a]; args[0] = ch.x; args[1] = ch.y; args[2] = ch.maxItems; return 0; }
			case 32: { Item it = Main.chest[a].item[b]; if (it == null) return -1; args[0] = it.type; args[1] = it.stack; return 1; }
			case 33: { Chest ch = Main.chest[a]; int n = ch.maxItems; for (int j = 0; j < n; j++) ch.item[j] = new Item(); return 0; }
			case 34: Chest.DestroyChest(a, b); return 0;
			case 35: Main.tile[a, b].ClearTile(); return 0;
			case 36:
				NetMessage.SendData(34, -1, -1, null, a, args[0], args[1], 0f, b);
				NetMessage.SendTileSquare(-1, args[0], args[1], 3);
				return 0;
			case 37:
			{
				int n = NPC.NewNPC(p.GetNPCSource_TileInteraction(a, b), a * 16 + 16, b * 16 + 32, c);
				Main.npc[n].whoAmI = n;
				NetMessage.SendData(23, -1, -1, null, n);
				Main.npc[n].BigMimicSpawnSmoke();
				return 0;
			}
			case 38: return TileObjectData.CustomPlace(a, 0) ? 1 : 0;
			case 39: { TileObjectData d = TileObjectData.GetTileData(a, 0); return d == null ? -1 : d.Width; }
			case 40: Projectile.UseGasTrapInChest(a, Main.chest[a], b, args[0], args[1]); return 0;
			case 41: Projectile.NewProjectile(position: new Vector2(args[0], args[1]), spawnSource: p.GetProjectileSource_TileInteraction(a, b), velocity: Vector2.Zero, Type: 1007, Damage: 10, KnockBack: 0f, Owner: Main.myPlayer); return 0;
			default: throw new InvalidOperationException("unknown player misc op " + op);
			}
		}
		catch (Exception e)
		{
			_pending = e;
			return THREW;
		}
	}

	private static bool Run(Player p, Mount m, int entry, int a, int b, int c, out int r0, out int r1, out int r2)
	{
		Player sp = _p; Mount sm = _m; Vector2 sf = _found; Exception se = _pending;
		_p = p; _m = m; _pending = null;
		int* r = stackalloc int[3];
		int status;
		Exception e;
		try
		{
			status = trs_player_misc(entry, a, b, c, _opPtr, r);
			e = _pending;
		}
		finally
		{
			_p = sp; _m = sm; _found = sf; _pending = se;
		}
		Calls++;
		r0 = r[0]; r1 = r[1]; r2 = r[2];
		if (status == 2 && e != null) ExceptionDispatchInfo.Capture(e).Throw();
		if (status == 1) { Console.WriteLine("[PLAYER-MISC] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[PLAYER-MISC] native call failed (status " + status + "); stays managed from now on"); _ready = 0; return false; }
		return true;
	}

	public static bool ChangeDir(Player p, int dir) => Run(p, null, 0, dir, 0, 0, out _, out _, out _);
	public static bool RemoveAllGrapplingHooks(Player p) => Run(p, null, 1, 0, 0, 0, out _, out _, out _);
	public static bool PlayerNoSpaceTeleport(Player p) => Run(p, null, 2, 0, 0, 0, out _, out _, out _);
	public static bool QuickMinecart(Player p) => Run(p, null, 3, 0, 0, 0, out _, out _, out _);

	public static bool QuickMinecartSnap(Player p, out bool result)
	{
		bool ran = Run(p, null, 4, 0, 0, 0, out int r, out _, out _);
		result = r != 0;
		return ran;
	}

	public static bool IsRope(int x, int y, int range, out bool result, out int top, out int bottom)
	{
		bool ran = Run(null, null, 5, x, y, range, out int r, out top, out bottom);
		result = r != 0;
		return ran;
	}

	public static bool CanMount(Mount m, int type, Player p, out bool result)
	{
		bool ran = Run(p, m, 6, type, 0, 0, out int r, out _, out _);
		result = r != 0;
		return ran;
	}

	public static bool TryDismountWithResult(Mount m, Player p, out Mount.DismountCheckResult result)
	{
		bool ran = Run(p, m, 7, 0, 0, 0, out int r, out _, out _);
		result = (Mount.DismountCheckResult)r;
		return ran;
	}

	public static bool BigMimicSummonCheck(int x, int y, Player user, out bool result)
	{
		bool ran = Run(user, null, 8, x, y, 0, out int r, out _, out _);
		result = r != 0;
		return ran;
	}

	public static bool GasTrapCheck(int x, int y, Player user, out bool result)
	{
		bool ran = Run(user, null, 9, x, y, 0, out int r, out _, out _);
		result = r != 0;
		return ran;
	}
}
