using System;
using System.Reflection;
using System.Runtime.InteropServices;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Plan 72, 10b-9h2c: the tile-damage buffer `HitTile` runs natively (`terraria_rs` `hit_tile`). The objects stay managed (the client draws the cracks
// from them): each call pins the object's `data` (`HitTileObject[501]`) and `order` (`int[501]`) arrays and passes `bufferLocation` by reference, so
// the native methods work on the managed buffer in place. The private fields are reached through cached reflection; `HitTile.rand` (the class's
// own stream), `lastCrack`, `Main.rand` and the tile reads of `Prune` are host operations. When an operation throws, the native side stops at
// once and the exception is rethrown here. The rewriter mode `hit-tile-native` makes the first statement of the eight methods a call here under
// `Live`; with RUST_LIVE off, or when the library or the layout check fails, the managed bodies run unchanged. The constructor stays managed.
internal static unsafe class HitTileBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, double* result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_hit_tile_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_hit_tile(int m, HitTile.HitTileObject* data, int* order, int* bufferLocation, int a, int b, int c, IntPtr host, int* result);

	private const int THREW = int.MinValue;
	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	internal static long Calls;
	private static Exception _pending;
	private static FieldInfo _order, _bufferLocation, _rand, _lastCrack;

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_hit_tile_layout();
				if (size != sizeof(HitTile.HitTileObject)) { Console.WriteLine("[HIT-TILE] layout mismatch (native " + size + ", managed " + sizeof(HitTile.HitTileObject) + "); stays managed"); return false; }
				const BindingFlags I = BindingFlags.Instance | BindingFlags.NonPublic, S = BindingFlags.Static | BindingFlags.NonPublic;
				_order = typeof(HitTile).GetField("order", I);
				_bufferLocation = typeof(HitTile).GetField("bufferLocation", I);
				_rand = typeof(HitTile).GetField("rand", S);
				_lastCrack = typeof(HitTile).GetField("lastCrack", S);
				if (_order == null || _bufferLocation == null || _rand == null || _lastCrack == null) { Console.WriteLine("[HIT-TILE] HitTile fields not found; stays managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[HIT-TILE] HitTile runs natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[HIT-TILE] native HitTile unavailable, stays managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int a, int b, double* result)
	{
		try
		{
			switch (op)
			{
			case 1:
			{
				UnifiedRandom r = (UnifiedRandom)_rand.GetValue(null);
				if (r == null) { r = new UnifiedRandom((int)DateTime.Now.Ticks); _rand.SetValue(null, r); }
				return r.Next(a);
			}
			case 2: return (int)_lastCrack.GetValue(null);
			case 3: _lastCrack.SetValue(null, a); return 0;
			case 4: *result = Main.rand.NextDouble(); return 0;
			case 5: { Tile t = Main.tile[a, b]; return t == null ? -1 : (t.active() ? 1 : 0) | t.wall << 1; }
			case 6: throw new NullReferenceException("Object reference not set to an instance of an object");
			default: return 0;
			}
		}
		catch (Exception e)
		{
			_pending = e;
			return THREW;
		}
	}

	private static bool Run(HitTile ht, int m, int a, int b, int c, out int result)
	{
		int[] order = (int[])_order.GetValue(ht);
		int loc = (int)_bufferLocation.GetValue(ht);
		int r = 0, status;
		Exception saved = _pending;
		_pending = null;
		Exception e;
		try
		{
			fixed (HitTile.HitTileObject* d = ht.data)
			fixed (int* o = order)
				status = trs_hit_tile(m, d, o, &loc, a, b, c, _opPtr, &r);
			e = _pending;
		}
		finally
		{
			_pending = saved;
		}
		_bufferLocation.SetValue(ht, loc);
		Calls++;
		result = r;
		if (status == 2 && e != null) throw new InvalidOperationException("native HitTile: a host operation threw", e);
		if (status == 4) throw new IndexOutOfRangeException("Index was outside the bounds of the array.");
		if (status == 1) { Console.WriteLine("[HIT-TILE] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[HIT-TILE] native HitTile failed (status " + status + "); it stays managed from now on"); _ready = 0; }
		return true;
	}

	public static bool TryFinding(HitTile ht, int x, int y, int hitType, out int result) => Run(ht, 0, x, y, hitType, out result);
	public static bool TryClearingAndPruning(HitTile ht, int x, int y, int hitType) => Run(ht, 1, x, y, hitType, out _);
	public static bool HitObject(HitTile ht, int x, int y, int hitType, out int result) => Run(ht, 2, x, y, hitType, out result);
	public static bool UpdatePosition(HitTile ht, int tileId, int x, int y) => Run(ht, 3, tileId, x, y, out _);
	public static bool AddDamage(HitTile ht, int tileId, int damageAmount, bool updateAmount, out int result) => Run(ht, 4, tileId, damageAmount, updateAmount ? 1 : 0, out result);
	public static bool Clear(HitTile ht, int tileId) => Run(ht, 5, tileId, 0, 0, out _);
	public static bool Prune(HitTile ht) => Run(ht, 6, 0, 0, 0, out _);
	public static bool ClearThisTile(HitTile ht, int x, int y) => Run(ht, 7, x, y, 0, out _);
}
