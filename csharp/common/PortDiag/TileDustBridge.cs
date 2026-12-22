using System;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

// Plan 72, 10b-9a: `WorldGen.KillTile_MakeTileDust` picks its dust natively (`terraria_rs` `tile_dust`): the whole per-tile-type chain with every
// `Main.rand` draw in vanilla's order, then `TileDustSpawn.Run` makes the `Dust.NewDust` call and the writes on `Main.dust[n]` as vanilla does.
// The random stream is the shared `Main.rand` (`WorldGen.genRand` is the same object), drawn through the host callback (`Op`), so the single
// stream and its order hold. The rewriter mode `tile-dust-native` makes the first statement of the method `if (TileDustBridge.Live &&
// TileDustBridge.TryNative(i, j, tileCache, out int r)) return r;`; with RUST_LIVE off, or when the library or the layout check fails, the
// managed body runs unchanged.
[StructLayout(LayoutKind.Sequential)]
internal struct TileDustSpawnRecord
{
	public int Variant, DustType, Dx, Dy, VelX, VelY;
}

internal static unsafe class TileDustBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_tile_dust_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_tile_dust_choose(int i, int j, int ty, int fx, int fy, int liq, IntPtr host, TileDustSpawnRecord* @out);

	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	private static long _calls;
	private static Exception _pending; // an exception of a host read (an index outside `Main.tile`), rethrown once the native call has returned

	/// True when `KillTile_MakeTileDust` runs natively: RUST_LIVE=1, the library loads and the layout agrees.
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_tile_dust_layout();
				if (size != Marshal.SizeOf<TileDustSpawnRecord>()) { Console.WriteLine("[TILE-DUST] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<TileDustSpawnRecord>() + "); the tile dust stays managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[TILE-DUST] KillTile_MakeTileDust picks its dust natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[TILE-DUST] native tile dust unavailable, stays managed: " + e.Message);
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
			// A managed exception must not cross the native frames: answer "null tile" and rethrow after the call, as vanilla's read would throw.
			_pending ??= e;
			return -1;
		}
	}

	private static int Op2(int op, int a, int b)
	{
		switch (op)
		{
		case 1: return Main.rand.Next(a);
		case 2: return Main.rand.Next(a, b);
		case 3:
		{
			Tile t = Main.tile[a, b];
			if (t == null) return -1;
			return t.type | (t.active() ? 0x10000 : 0) | (Main.tileSolid[t.type] ? 0x20000 : 0);
		}
		case 4: return WorldGen.SolidTile(a, b) ? 1 : 0;
		case 5: return Main.maxTilesX;
		default: return 0;
		}
	}

	/// The `KillTile_MakeTileDust` hook: true when the native choice ran and `result` is the method's return value. False only before any
	/// random draw was made (a native failure), when the managed body then runs.
	public static bool TryNative(int i, int j, Tile tileCache, out int result)
	{
		TileDustSpawnRecord s;
		_pending = null;
		int status = trs_tile_dust_choose(i, j, tileCache.type, tileCache.frameX, tileCache.frameY, tileCache.liquid, _opPtr, &s);
		if (_pending != null)
		{
			Exception e = _pending;
			_pending = null;
			throw new InvalidOperationException("native KillTile_MakeTileDust: a tile read threw", e);
		}
		if (status != 0)
		{
			Console.WriteLine("[TILE-DUST] native choice failed (status " + status + "); the tile dust stays managed from now on");
			_ready = 0;
			result = 0;
			return false;
		}
		_calls++;
		result = TileDustSpawn.Run(i, j, s.Variant, s.DustType, s.Dx, s.Dy, s.VelX, s.VelY);
		return true;
	}
}
