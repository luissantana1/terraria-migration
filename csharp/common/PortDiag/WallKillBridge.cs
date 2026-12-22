using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-9h2: breaking a wall runs natively (`terraria_rs` `wall_kill`). 9h2a: `WorldGen.KillWall_MakeWallDust` chooses its dust natively
// (the generated per-wall table with every `genRand` draw in vanilla's order, `genRand` being `Main.rand` drawn through `Op`), then the spawn tail
// below makes the `Dust.NewDust` call and its writes as vanilla does; `KillWall_PlaySounds` chooses natively and plays here. 9h2b: `KillWall`
// itself, `KillWall_CheckFailure`, `KillWall_DropItems` and `KillWall_GetItemDrops` (the generated drop table) run natively; the tile reads and
// writes, `Item.NewItem`, `SquareWallFrame` and `TileFrame` are managed calls made in place through `Op`. The rewriter mode `wall-kill-native` makes
// the first statement of each method a call here under `Live`; with RUST_LIVE off, or when the library fails, the managed bodies run unchanged.
// A managed exception inside an op turns the later ops into no-ops and is rethrown once the native call returns.
internal static unsafe class WallKillBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int c);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_wall_dust_choose(int w, IntPtr host, int* result);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_wall_sound(int w);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_kill_wall(int i, int j, int fail, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_wall_check_failure(int fail, int w, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_wall_drop_items(int i, int j, int w, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_wall_item_drop(int w);

	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	internal static long CallsDust, CallsSound, CallsKill;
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
				trs_wall_sound(0);
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[WALL-KILL] KillWall_MakeWallDust and KillWall_PlaySounds run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[WALL-KILL] native wall breaking unavailable, stays managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int a, int b, int c)
	{
		if (_pending != null) return 0;
		try
		{
			return Op2(op, a, b, c);
		}
		catch (Exception e)
		{
			_pending = e;
			return 0;
		}
	}

	private static int Op2(int op, int a, int b, int c)
	{
		switch (op)
		{
		case 1: return Main.rand.Next(a);
		case 2: return Main.rand.Next(a, b);
		case 10: return a == 0 ? Main.maxTilesX : Main.maxTilesY;
		case 11: return Main.tile[a, b] != null ? 1 : 0;
		case 12: Main.tile[a, b] = new Tile(); return 0;
		case 13: return Main.tile[a, b].wall;
		case 14: return Main.wallDungeon[a] ? 1 : 0;
		case 15: return (NPC.downedBoss3 ? 1 : 0) | (NPC.downedGolemBoss ? 2 : 0);
		case 16: PlaySound(a, b, c); return 0;
		case 17: Spawn(a, b, c & 0xff, (c >> 8) - 1); return 0;
		case 18: Item.NewItem(WorldGen.GetItemSource_FromWallBreak(a, b), a * 16, b * 16, 16, 16, c); return 0;
		case 19: { Tile t = Main.tile[a, b]; t.wall = 0; t.ClearWallPaintAndCoating(); return 0; }
		case 20: WorldGen.SquareWallFrame(a, b); return 0;
		case 21: { Tile t = Main.tile[a, b]; return t.type >= 0 && t.type < TileID.Count && TileID.Sets.FramesOnKillWall[t.type] ? 1 : 0; }
		case 22: WorldGen.TileFrame(a, b); return 0;
		default: return 0;
		}
	}

	private static void PlaySound(int i, int j, int s)
	{
		if (s == -25) SoundEngine.PlaySound(SoundID.NPCHit25, i * 16, j * 16);
		else SoundEngine.PlaySound(s, i * 16, j * 16);
	}

	// KillWall_MakeWallDust's spawn tail (pristine 62751-62768).
	private static void Spawn(int i, int j, int variant, int num)
	{
		switch (variant)
		{
		case 1: Main.dust[Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num)].velocity *= 0.4f; break;
		case 2: { int num2 = Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, 66, 0f, 0f, 100, new Color(Main.DiscoR, Main.DiscoG, Main.DiscoB), 0.75f); Main.dust[num2].noGravity = true; break; }
		case 3: Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num, 0f, 0f, 75, new Color(0, 80, 255, 100), 0.75f); break;
		case 4: Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, num); break;
		}
	}

	private delegate int Call(IntPtr host);

	private static int Run(Call call)
	{
		Exception se = _pending;
		_pending = null;
		int r;
		Exception e;
		try
		{
			r = call(_opPtr);
			e = _pending;
		}
		finally
		{
			_pending = se;
		}
		if (e != null) throw new InvalidOperationException("native wall break: a managed call threw", e);
		if (r == -3) { Console.WriteLine("[WALL-KILL] native call failed; it stays managed from now on"); _ready = 0; }
		return r;
	}

	/// The `KillWall` hook: true when the native body ran.
	public static bool TryKillWall(int i, int j, bool fail)
	{
		CallsKill++;
		return Run(h => trs_kill_wall(i, j, fail ? 1 : 0, h)) != -2;
	}

	/// The `KillWall_CheckFailure` hook.
	public static bool TryCheckFailure(bool fail, Tile tileCache, out bool result)
	{
		int r = Run(h => trs_wall_check_failure(fail ? 1 : 0, tileCache.wall, h));
		result = r == 1;
		return r >= 0;
	}

	/// The `KillWall_DropItems` hook.
	public static bool TryDropItems(int i, int j, Tile tileCache) => Run(h => trs_wall_drop_items(i, j, tileCache.wall, h)) != -2;

	/// The `KillWall_GetItemDrops` hook.
	public static bool TryGetItemDrops(Tile tileCache, out int result)
	{
		result = trs_wall_item_drop(tileCache.wall);
		return true;
	}

	/// The `KillWall_MakeWallDust` hook: true when the native choice ran (and the spawn below was made).
	public static bool TryMakeWallDust(int i, int j, Tile tileCache)
	{
		int* r = stackalloc int[2];
		int status = trs_wall_dust_choose(tileCache.wall, _opPtr, r);
		if (status != 0)
		{
			Console.WriteLine("[WALL-KILL] native wall dust failed (status " + status + "); it stays managed from now on");
			_ready = 0;
			return status == 2; // a panic after draws: the managed body must not draw again
		}
		CallsDust++;
		Spawn(i, j, r[0], r[1]);
		return true;
	}

	/// The `KillWall_PlaySounds` hook.
	public static bool TryPlaySounds(int i, int j, Tile tileCache)
	{
		CallsSound++;
		PlaySound(i, j, trs_wall_sound(tileCache.wall));
		return true;
	}
}
