using System;
using System.Runtime.InteropServices;
using Terraria.ID;
using Terraria.ObjectData;

namespace Terraria.PortDiag;

// Plan 72, 10b-9g1: `WorldGen.PlaceLiquid` and the body of `Liquid.AddWater` (`AddWaterCSharp`, behind the liquid module's native admission
// gate) run natively (`terraria_rs` `liquid_place`). The decisions are native; the tile reads and writes, `SquareTileFrame`, `PlaceTile`, the liquid
// list (`Main.liquid`, `numLiquid`, `LiquidBuffer`), the water and lava death checks, `KillTile`, the liquid module's reference record and the sends
// are managed calls made in place through the host callback (`Op`). The rewriter mode `liquid-place-native` makes the first statement of both
// methods a call here under `Live`; with RUST_LIVE off, or when the library or the layout check fails, the managed bodies run unchanged. A
// managed exception inside an op turns the later ops into no-ops and is rethrown once the native call returns.
[StructLayout(LayoutKind.Sequential)]
internal struct LiquidPlaceCtx
{
	public int MaxTilesX, MaxTilesY, NetMode, Generating;
}

internal static unsafe class LiquidPlaceBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int c);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_place_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_place(LiquidPlaceCtx* ctx, int x, int y, int liquidType, int amount, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_liquid_add_water(LiquidPlaceCtx* ctx, int x, int y, IntPtr host);

	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	internal static long CallsPlace, CallsAdd;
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
				int size = trs_liquid_place_layout();
				if (size != Marshal.SizeOf<LiquidPlaceCtx>()) { Console.WriteLine("[LIQUID-PLACE] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<LiquidPlaceCtx>() + "); stays managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[LIQUID-PLACE] WorldGen.PlaceLiquid and Liquid.AddWater run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[LIQUID-PLACE] native liquid placement unavailable, stays managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int a, int b, int c)
	{
		if (_pending != null) return op == 1 ? -1 : 0;
		try
		{
			return Op2(op, a, b, c);
		}
		catch (Exception e)
		{
			_pending = e;
			return op == 1 ? -1 : 0;
		}
	}

	private static int Op2(int op, int a, int b, int c)
	{
		switch (op)
		{
		case 1:
		{
			Tile t = Main.tile[a, b];
			if (t == null) return -1;
			return t.type | (t.active() ? 1 << 16 : 0) | (t.nactive() ? 1 << 17 : 0) | (t.checkingLiquid() ? 1 << 18 : 0) | (t.lava() ? 1 << 19 : 0) | (t.liquidType() & 0xf) << 20 | t.liquid << 24;
		}
		case 2: return (Main.tileSolid[a] ? 1 : 0) | (Main.tileSolidTop[a] ? 2 : 0);
		case 3: Main.tile[a, b].liquidType(c); return 0;
		case 4: Main.tile[a, b].liquid = (byte)c; return 0;
		case 5: WorldGen.SquareTileFrame(a, b); return 0;
		case 6: NetMessage.sendWater(a, b); return 0;
		case 7: WorldGen.PlaceTile(a, b, c, mute: true); return 0;
		case 8: NetMessage.SendTileSquare(-1, a, b, (TileChangeType)c); return 0;
		case 10: RecordReference(a, b); return 0;
		case 11: return a == 0 ? Liquid.numLiquid : Liquid.curMaxLiquid;
		case 12: LiquidBuffer.AddBuffer(a, b); return 0;
		case 13:
		{
			Tile t = Main.tile[a, b];
			t.checkingLiquid(checkingLiquid: true);
			t.skipLiquid(skipLiquid: false);
			Main.liquid[Liquid.numLiquid].kill = 0;
			Main.liquid[Liquid.numLiquid].x = a;
			Main.liquid[Liquid.numLiquid].y = b;
			Main.liquid[Liquid.numLiquid].delay = 0;
			Liquid.numLiquid++;
			return 0;
		}
		case 14: Liquid.NetSendLiquid(a, b); return 0;
		case 15: return (c != 0 ? TileObjectData.CheckLavaDeath(Main.tile[a, b]) : TileObjectData.CheckWaterDeath(Main.tile[a, b])) ? 1 : 0;
		case 16: WorldGen.KillTile(a, b); return 0;
		case 17: NetMessage.SendData(17, -1, -1, null, 0, a, b); return 0;
		default: return 0;
		}
	}

	// The liquid module's reference record (LiquidBridge in both trees; a no-op when it is not recording).
	private static void RecordReference(int x, int y) => global::Terraria.PortDiag.LiquidBridge.RecordReferenceAddWater(x, y);

	private static LiquidPlaceCtx Pack() => new LiquidPlaceCtx { MaxTilesX = Main.maxTilesX, MaxTilesY = Main.maxTilesY, NetMode = Main.netMode, Generating = WorldGen.isGeneratingOrLoadingWorld ? 1 : 0 };

	private delegate int Call(LiquidPlaceCtx* ctx, IntPtr host);

	private static int Run(Call call)
	{
		LiquidPlaceCtx c = Pack();
		Exception se = _pending;
		_pending = null;
		int status;
		Exception pending;
		try
		{
			status = call(&c, _opPtr);
			pending = _pending;
		}
		finally
		{
			_pending = se;
		}
		if (pending != null) throw new InvalidOperationException("native PlaceLiquid/AddWater: a managed call threw", pending);
		return status;
	}

	public static bool TryPlaceLiquid(int x, int y, byte liquidType, byte amount, out bool result)
	{
		CallsPlace++;
		int r = Run((c, h) => trs_liquid_place(c, x, y, liquidType, amount, h));
		result = r == 1;
		if (r < 0) { Console.WriteLine("[LIQUID-PLACE] native PlaceLiquid failed (" + r + ")" + (r == -2 ? "; managed body runs" : "; stays managed from now on")); if (r == -3) _ready = 0; return r == -3; }
		return true;
	}

	public static bool TryAddWater(int x, int y)
	{
		CallsAdd++;
		int r = Run((c, h) => trs_liquid_add_water(c, x, y, h));
		if (r < 0) { Console.WriteLine("[LIQUID-PLACE] native AddWater failed (" + r + ")" + (r == -2 ? "; managed body runs" : "; stays managed from now on")); if (r == -3) _ready = 0; return r == -3; }
		return true;
	}
}
