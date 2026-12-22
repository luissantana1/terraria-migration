using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.Enums;
using Terraria.ObjectData;

namespace Terraria.PortDiag;

// Plan 72, 10b-9d: `TileObject.CanPlace`, `TileObject.Place` and `WorldGen.IsTileReplaceable` run natively (`terraria_rs` `tile_object`), statement for
// statement, every `Main.rand` draw in vanilla's order. `TileObjectData` stays the managed table (it has mod-added rows): the native side takes a
// snapshot of the fields it reads with one operation (`DATA`) and calls the data class's methods (`LiquidPlace`, `isValid*Anchor`, `CalculatePlacementStyle`,
// the placement hooks) as host operations. Tile reads and writes use the 9c operations and `Framing.GetTileSafely` semantics; the preview data
// (`TileObject.objectPreview` and the two caches) is mutated by host operations in vanilla's order. The rewriter mode `tile-object-native` makes the first
// statement of each method a `TileObjectBridge` call under `Live`; with RUST_LIVE off or a native failure the managed bodies run unchanged.
[StructLayout(LayoutKind.Sequential)]
internal struct TileObjectRecord
{
	public int XCoord, YCoord, Type, Style, Alternate, Random;
}

internal static unsafe class TileObjectBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int* args, int n);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_tile_object_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_tile_object_can_place(int x, int y, int type, int style, int dir, int onlyCheck, int forcedHas, int forced, IntPtr host, TileObjectRecord* @out, int* result);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_tile_object_place(TileObjectRecord* obj, IntPtr host, int* result);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_is_tile_replaceable(int x, int y, IntPtr host, int* result);

	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	private static Exception _pending; // an exception of a host operation, rethrown once the native call has returned
	private static readonly List<int> _outs = new List<int>();

	/// True when the native bodies run: RUST_LIVE=1, the library loads and the layout agrees.
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_tile_object_layout();
				if (size != Marshal.SizeOf<TileObjectRecord>()) { Console.WriteLine("[TILE-OBJECT] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<TileObjectRecord>() + "); tile objects stay managed"); return false; }
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[TILE-OBJECT] TileObject.CanPlace, TileObject.Place and IsTileReplaceable run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[TILE-OBJECT] native tile objects unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int* a, int n)
	{
		try
		{
			return Op2(op, a, n);
		}
		catch (Exception e)
		{
			// A managed exception must not cross the native frames: answer 0 and rethrow after the call, as vanilla's statement would have thrown.
			_pending ??= e;
			return 0;
		}
	}

	private static Tile Safe(int x, int y)
	{
		if (!WorldGen.InWorld(x, y)) return new Tile();
		Tile tile = Main.tile[x, y];
		if (tile == null)
		{
			tile = new Tile();
			Main.tile[x, y] = tile;
		}
		return tile;
	}

	private static TileObjectData Data(int* a) => TileObjectData.GetTileData(a[0], a[1], a[2]);

	private static int Op2(int op, int* a, int n)
	{
		switch (op)
		{
		case 20:
		{
			TileObjectData d = TileObjectData.GetTileData(a[0], a[1], a[2]);
			if (d == null) return 0;
			_outs.Clear();
			_outs.Add(d.Width); _outs.Add(d.Height); _outs.Add(d.Origin.X); _outs.Add(d.Origin.Y); _outs.Add(d.RandomStyleRange); _outs.Add(d.AlternatesCount); _outs.Add((int)d.Direction);
			foreach (AnchorData an in new[] { d.AnchorTop, d.AnchorBottom, d.AnchorLeft, d.AnchorRight }) { _outs.Add((int)an.type); _outs.Add(an.tileCount); _outs.Add(an.checkStart); }
			_outs.Add(d.AnchorWall ? 1 : 0); _outs.Add(d.FlattenAnchors ? 1 : 0); _outs.Add(d.StyleWrapLimit); _outs.Add(d.StyleLineSkip); _outs.Add(d.StyleHorizontal ? 1 : 0);
			_outs.Add(d.CoordinateFullWidth); _outs.Add(d.CoordinateFullHeight); _outs.Add(d.CoordinateWidth); _outs.Add(d.CoordinatePadding);
			_outs.Add(d.HookPlaceOverride.hook != null ? 1 : 0); _outs.Add(d.HookPlaceOverride.processedCoordinates ? 1 : 0);
			_outs.Add(d.HookCheckIfCanPlace.hook != null ? 1 : 0); _outs.Add(d.HookCheckIfCanPlace.processedCoordinates ? 1 : 0);
			int[] spec = d.SpecificRandomStyles; int[] heights = d.CoordinateHeights;
			_outs.Add(spec == null ? -1 : spec.Length); _outs.Add(heights.Length);
			_outs.AddRange(heights);
			if (spec != null) _outs.AddRange(spec);
			return 1;
		}
		case 90: return _outs[a[0]];
		case 22:
		{
			Tile t = Safe(a[0], a[1]);
			switch (a[2])
			{
			case 1: return t.type;
			case 2: return t.active() ? 1 : 0;
			case 3: return t.nactive() ? 1 : 0;
			case 4: return t.wall;
			case 5: return t.liquid;
			case 6: return t.frameX;
			case 7: return t.frameY;
			case 8: return t.halfBrick() ? 1 : 0;
			case 9: return t.slope();
			case 10: return t.bottomSlope() ? 1 : 0;
			case 11: return t.checkingLiquid() ? 1 : 0;
			case 13: return t.blockType();
			case 14: return t.topSlope() ? 1 : 0;
			default: throw new InvalidOperationException("unknown tile field " + a[2]);
			}
		}
		case 23:
		{
			Tile t = Safe(a[0], a[1]);
			int v = a[3];
			switch (a[2])
			{
			case 1: t.type = (ushort)v; break;
			case 2: t.active(v != 0); break;
			case 6: t.frameX = (short)v; break;
			case 7: t.frameY = (short)v; break;
			default: throw new InvalidOperationException("unknown tile field " + a[2]);
			}
			return 0;
		}
		case 24: return Data(a).LiquidPlace(Safe(a[3], a[4])) ? 1 : 0;
		case 25: return Data(a).isValidWallAnchor(a[3]) ? 1 : 0;
		case 26: return Data(a).isValidTileAnchor(a[3]) ? 1 : 0;
		case 27: return Data(a).isValidAlternateAnchor(a[3]) ? 1 : 0;
		case 28: return Data(a).CalculatePlacementStyle(a[1], a[2], a[3]);
		case 29: return TileObjectData.PlatformFrameWidth();
		case 30: return WorldGen.PlatformProperTopFrame((short)a[0]) ? 1 : 0;
		case 31:
		{
			TileObjectData d = Data(a);
			return d.HookPlaceOverride.hook(a[3], a[4], a[0], a[1], 1, a[2]) == d.HookPlaceOverride.badReturn ? 1 : 0;
		}
		case 32:
		{
			TileObjectData d = Data(a);
			return d.HookCheckIfCanPlace.hook(a[3], a[4], a[0], a[1], a[5], a[2]) == d.HookCheckIfCanPlace.badReturn && d.HookCheckIfCanPlace.badResponse == 0 ? 1 : 0;
		}
		case 33: WorldGen.KillTile(a[0], a[1]); return 0;
		case 34: NetMessage.SendData(17, -1, -1, null, 0, a[0], a[1]); return 0;
		case 35: return Main.netMode;
		case 36: WorldGen.SlopeTile(a[0], a[1]); return 0;
		case 40: TileObject.objectPreview.Reset(); return 0;
		case 41:
		{
			TileObjectPreviewData p = TileObject.objectPreview;
			p.Active = true;
			p.Type = (ushort)a[0];
			p.Style = (short)a[1];
			p.Alternate = a[2];
			p.Size = new Point16(a[3], a[4]);
			p.ObjectStart = new Point16(a[5], a[6]);
			p.Coordinates = new Point16(a[7], a[8]);
			return 0;
		}
		case 42: TileObject.objectPreview[a[0], a[1]] = a[2]; return 0;
		case 43: TileObject.objectPreview.AllInvalid(); return 0;
		case 44:
			if (TileObjectPreviewData.placementCache == null) TileObjectPreviewData.placementCache = new TileObjectPreviewData();
			TileObjectPreviewData.placementCache.Reset();
			return 0;
		case 45: TileObjectPreviewData.placementCache.CopyFrom(TileObject.objectPreview); return 0;
		case 46: TileObject.objectPreview.CopyFrom(TileObjectPreviewData.placementCache); return 0;
		case 47:
			if (TileObjectPreviewData.randomCache == null) TileObjectPreviewData.randomCache = new TileObjectPreviewData();
			return 0;
		case 48:
		{
			TileObjectPreviewData r = TileObjectPreviewData.randomCache;
			switch (a[0])
			{
			case 0: return r.Type;
			case 1: return r.Coordinates.X;
			case 2: return r.Coordinates.Y;
			case 3: return r.ObjectStart.X;
			case 4: return r.ObjectStart.Y;
			default: return r.Random;
			}
		}
		case 49: TileObject.objectPreview.Random = a[0]; return 0;
		case 50: TileObjectPreviewData.randomCache.CopyFrom(TileObject.objectPreview); return 0;
		default: return TilePlaceBridge.Op2(op, a, n);
		}
	}

	private static void Done(Exception saved, int status, string what)
	{
		Exception e = _pending;
		_pending = saved;
		if (e != null) throw new InvalidOperationException("native " + what + ": a host operation threw", e);
		if (status != 0)
		{
			Console.WriteLine("[TILE-OBJECT] native " + what + " failed (status " + status + "); tile objects stay managed from now on");
			_ready = 0;
		}
	}

	/// The `CanPlace` hook: true when the native body ran (`objectData` and `result` are set).
	public static bool TryCanPlace(int x, int y, int type, int style, int dir, out TileObject objectData, bool onlyCheck, int? forcedRandom, out bool result)
	{
		objectData = TileObject.Empty;
		result = false;
		Exception saved = _pending;
		_pending = null;
		TileObjectRecord o = default;
		int r = 0;
		int status = trs_tile_object_can_place(x, y, type, style, dir, onlyCheck ? 1 : 0, forcedRandom.HasValue ? 1 : 0, forcedRandom ?? 0, _opPtr, &o, &r);
		if (status == 3) { _pending = saved; return false; } // vanilla throws here: the managed body runs for this call and throws as vanilla does
		Done(saved, status, "TileObject.CanPlace");
		if (status != 0) return false;
		objectData.xCoord = o.XCoord; objectData.yCoord = o.YCoord; objectData.type = o.Type; objectData.style = o.Style; objectData.alternate = o.Alternate; objectData.random = o.Random;
		result = r != 0;
		return true;
	}

	/// The `Place` hook.
	public static bool TryPlace(TileObject toBePlaced, out bool result)
	{
		result = false;
		Exception saved = _pending;
		_pending = null;
		TileObjectRecord o = new TileObjectRecord { XCoord = toBePlaced.xCoord, YCoord = toBePlaced.yCoord, Type = toBePlaced.type, Style = toBePlaced.style, Alternate = toBePlaced.alternate, Random = toBePlaced.random };
		int r = 0;
		int status = trs_tile_object_place(&o, _opPtr, &r);
		Done(saved, status, "TileObject.Place");
		if (status != 0) return false;
		result = r != 0;
		return true;
	}

	/// The `IsTileReplaceable` hook.
	public static bool TryIsTileReplaceable(int x, int y, out bool result)
	{
		result = false;
		Exception saved = _pending;
		_pending = null;
		int r = 0;
		int status = trs_is_tile_replaceable(x, y, _opPtr, &r);
		Done(saved, status, "IsTileReplaceable");
		if (status != 0) return false;
		result = r != 0;
		return true;
	}
}
