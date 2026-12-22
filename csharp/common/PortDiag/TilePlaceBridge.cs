using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.Enums;
using Terraria.ID;
using Terraria.ObjectData;

namespace Terraria.PortDiag;

// Plan 72, 10b-9c: `WorldGen.PlaceTile` and `WorldGen.KillTile_PlaySounds` run their decision logic natively (`terraria_rs` `tile_place`), statement for
// statement with every `Main.rand` draw in vanilla's order. Everything outside the methods' own locals is one host operation (`Op`) run in place on the
// live world: the tile reads and the tile setter writes (the same managed `Tile` setters the game uses today; under RUST_LIVE they write the native
// grid), the content sets, the world flags, the sound engine, and the managed helpers (`TilePlaceHelpers.Call`: SquareTileFrame, the Place* multi-tile
// helpers, PlaceObject, PlaceChest, ...). The rewriter mode `tile-place-native` makes the first statement of each method a `TilePlaceBridge` call under
// `Live`; with RUST_LIVE off, or when the library or the layout check fails, the managed bodies run unchanged. During world generation or loading the
// managed body runs (same result; it avoids the call overhead on millions of generated tiles).
internal static unsafe class TilePlaceBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int* args, int n);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_place_tile(int i, int j, int ty, int mute, int forced, int plr, int style, IntPtr host, int* @out);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_kill_tile_play_sounds(int i, int j, int fail, int tileType, int frameX, IntPtr host);

	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	private static Exception _pending; // an exception of a host operation, rethrown once the native call has returned

	/// True when the native bodies run: RUST_LIVE=1 and the library loads.
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				int r;
				if (trs_place_tile(0, 0, 0, 1, 0, -1, 0, IntPtr.Zero, &r) != 1) { Console.WriteLine("[TILE-PLACE] unexpected native answer; PlaceTile stays managed"); return false; }
				_ready = 1;
				Console.WriteLine("[TILE-PLACE] PlaceTile and KillTile_PlaySounds run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[TILE-PLACE] native tile placing unavailable, stays managed: " + e.Message);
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

	internal static bool SetLookup(int id, int idx)
	{
		switch (id)
		{
		case 1: return Main.tileSolid[idx];
		case 2: return Main.tileCut[idx];
		case 3: return Main.tileFrameImportant[idx];
		case 4: return Main.tileSolidTop[idx];
		case 5: return TileID.Sets.IsADripTile[idx];
		case 6: return TileID.Sets.Torches[idx];
		case 7: return TileID.Sets.ResetsHalfBrickPlacementAttempt[idx];
		case 8: return TileID.Sets.BreakableWhenPlacing[idx];
		case 9: return TileID.Sets.NotReallySolid[idx];
		case 10: return TileID.Sets.IsBeam[idx];
		case 11: return TileID.Sets.Platforms[idx];
		case 12: return TileID.Sets.tileMossBrick[idx];
		case 13: return TileID.Sets.BasicChest[idx];
		case 14: return TileID.Sets.TruncatesWalls[idx];
		case 15: return WallID.Sets.AllowsPlantsToGrow[idx];
		case 16: return Main.tileMoss[idx];
		case 17: return Main.tileAlch[idx];
		case 18: return Main.tileNoAttach[idx];
		case 19: return Main.tileTable[idx];
		case 20: return TileID.Sets.IsATreeTrunk[idx];
		case 21: return TileID.Sets.PreventsTileReplaceIfOnTopOfIt[idx];
		default: throw new InvalidOperationException("unknown set " + id);
		}
	}

	/// The 9c host operations (also used by `TileObjectBridge` for the tile reads and sets).
	internal static int Op2(int op, int* a, int n)
	{
		switch (op)
		{
		case 1: return Main.rand.Next(a[0]);
		case 2: return Main.rand.Next(a[0], a[1]);
		case 3:
		{
			Tile t = Main.tile[a[0], a[1]];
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
		case 4:
		{
			Tile t = Main.tile[a[0], a[1]];
			int v = a[3];
			switch (a[2])
			{
			case 1: t.type = (ushort)v; break;
			case 2: t.active(v != 0); break;
			case 6: t.frameX = (short)v; break;
			case 7: t.frameY = (short)v; break;
			case 8: t.halfBrick(v != 0); break;
			case 9: t.slope((byte)v); break;
			case 12: t.color((byte)v); break;
			default: throw new InvalidOperationException("unknown tile field " + a[2]);
			}
			return 0;
		}
		case 5: return Main.tile[a[0], a[1]] != null ? 1 : 0;
		case 6: Main.tile[a[0], a[1]] = new Tile(); return 0;
		case 7: return SetLookup(a[0], a[1]) ? 1 : 0;
		case 8:
			switch (a[0])
			{
			case 1: return WorldGen.isGeneratingOrLoadingWorld ? 1 : 0;
			case 2: return Main.remixWorld ? 1 : 0;
			case 3: return WorldGen.remixWorldGen ? 1 : 0;
			case 4: return Main.notTheBeesWorld ? 1 : 0;
			case 5: return Main.dontStarveWorld ? 1 : 0;
			case 6: return Main.tenthAnniversaryWorld ? 1 : 0;
			case 7: return Terraria.GameContent.SpecialSeedFeatures.RainbowSandAndBlackSandWalls ? 1 : 0;
			case 8: return Main.maxTilesX;
			case 9: return Main.maxTilesY;
			default: throw new InvalidOperationException("unknown flag " + a[0]);
			}
		case 9: return a[0] == 1 ? ((double)a[1] > Main.rockLayer ? 1 : 0) : ((double)a[1] > Main.worldSurface ? 1 : 0);
		case 10: return Main.player[a[0]].direction;
		case 11: Main.tile[a[0], a[1]].Clear(TileDataType.Tile | TileDataType.TilePaint | TileDataType.Slope); return 0;
		case 12:
		{
			TileObjectData d = TileObjectData.GetTileData(a[0], a[1]);
			return d != null && d.WaterPlacement != LiquidPlacement.Allowed ? 1 : 0;
		}
		case 13: SoundEngine.PlaySound(TilePlaceHelpers.Style(a[0]), a[1], a[2]); return 0;
		case 14: SoundEngine.PlaySound(a[0], a[1], a[2], a[3]); return 0;
		case 15: Dust.NewDust(new Vector2(a[0] * 16, a[1] * 16), 16, 16, 14); return 0;
		case 16: Minecart.PlaceTrack(Main.tile[a[0], a[1]], a[2]); return 0;
		case 17: return Collision.EmptyTile(a[0], a[1]) ? 1 : 0;
		case 90: return TilePlaceHelpers.Outs[a[0]];
		default:
		{
			int[] args = new int[n];
			for (int k = 0; k < n; k++) args[k] = a[k];
			return TilePlaceHelpers.Call(op, args);
		}
		}
	}

	/// The `PlaceTile` hook: true when the native body ran and `result` is the method's return value.
	public static bool TryPlaceTile(int i, int j, int type, bool mute, bool forced, int plr, int style, out bool result)
	{
		result = false;
		if (WorldGen.isGeneratingOrLoadingWorld) return false;
		Exception saved = _pending;
		_pending = null;
		int r;
		int status = trs_place_tile(i, j, type, mute ? 1 : 0, forced ? 1 : 0, plr, style, _opPtr, &r);
		Exception e = _pending;
		_pending = saved;
		if (e != null) throw new InvalidOperationException("native PlaceTile: a host operation threw", e);
		if (status != 0)
		{
			Console.WriteLine("[TILE-PLACE] native PlaceTile failed (status " + status + "); it stays managed from now on");
			_ready = 0;
			return false;
		}
		result = r != 0;
		return true;
	}

	/// The `KillTile_PlaySounds` hook: true when the native body ran.
	public static bool TryPlaySounds(int i, int j, bool fail, Tile tileCache)
	{
		Exception saved = _pending;
		_pending = null;
		int status = trs_kill_tile_play_sounds(i, j, fail ? 1 : 0, tileCache.type, tileCache.frameX, _opPtr);
		Exception e = _pending;
		_pending = saved;
		if (e != null) throw new InvalidOperationException("native KillTile_PlaySounds: a host operation threw", e);
		if (status != 0)
		{
			Console.WriteLine("[TILE-PLACE] native KillTile_PlaySounds failed (status " + status + "); it stays managed from now on");
			_ready = 0;
			return false;
		}
		return true;
	}
}
