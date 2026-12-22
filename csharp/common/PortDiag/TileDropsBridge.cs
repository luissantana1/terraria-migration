using System;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.GameContent.Tile_Entities;

namespace Terraria.PortDiag;

// Plan 72, 10b-9b: `WorldGen.KillTile_GetItemDrops` runs natively (`terraria_rs` `tile_drops`): the whole per-tile-type switch, with every `Main.rand`
// draw and every side effect in vanilla's order. Everything the method asks of the rest of the game is one host operation (`Op`) run in place on the
// live world: the table helpers, the draw-making helpers, the closest player's flags, the world flags and the side effects (see `tile_drops/mod.rs`
// `op`). The random stream is the shared `Main.rand` (`WorldGen.genRand` is the same object). The rewriter mode `tile-drops-native` makes the first
// statement of the method `if (TileDropsBridge.Live && TileDropsBridge.TryNative(...)) return;`; with RUST_LIVE off, or when the library, the layout
// check or a helper lookup fails, the managed body runs unchanged.
[StructLayout(LayoutKind.Sequential)]
internal struct TileDropsRecord
{
	public int DropItem, DropItemStack, SecondaryItem, SecondaryItemStack;
	public byte NoPrefix;
}

internal static unsafe class TileDropsBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int c, int d);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_tile_drops_layout();
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_tile_drops_run(int x, int y, int ty, int fx, int fy, int includeLarge, IntPtr host, TileDropsRecord* @out);

	private const BindingFlags AnyStatic = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static;

	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	private static Exception _pending; // an exception of a host operation, rethrown once the native call has returned
	private static Tile _tile; // the tile of the running call (`tileCache`)
	private static readonly int[] _outs = new int[4];
	private static MethodInfo _chests, _dressers, _campfire, _bottles, _platforms, _candles, _stalactite, _treeDrops, _playerForTile, _herb, _xmas, _npcSource;

	/// True when `KillTile_GetItemDrops` runs natively: RUST_LIVE=1, the library loads, the layout agrees and every helper is found.
	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int size = trs_tile_drops_layout();
				if (size != Marshal.SizeOf<TileDropsRecord>()) { Console.WriteLine("[TILE-DROPS] layout mismatch (native " + size + ", managed " + Marshal.SizeOf<TileDropsRecord>() + "); the tile drops stay managed"); return false; }
				Type w = typeof(WorldGen);
				_chests = w.GetMethod("GetItemDrop_Chests", AnyStatic, null, new[] { typeof(int), typeof(int), typeof(int) }, null);
				_dressers = w.GetMethod("GetItemDrop_Dressers", AnyStatic, null, new[] { typeof(int) }, null);
				_campfire = w.GetMethod("GetCampfireItemDrop", AnyStatic, null, new[] { typeof(int) }, null);
				_bottles = w.GetMethod("GetItemDrop_Bottles", AnyStatic, null, new[] { typeof(int) }, null);
				_platforms = w.GetMethod("GetItemDrop_Platforms", AnyStatic, null, new[] { typeof(int) }, null);
				_candles = w.GetMethod("GetItemDrop_Candles", AnyStatic, null, new[] { typeof(int) }, null);
				_stalactite = w.GetMethod("GetStalactiteEchoDrop", AnyStatic, null, new[] { typeof(int), typeof(int), typeof(int) }, null);
				_treeDrops = w.GetMethod("KillTile_GetTreeDrops", AnyStatic);
				_playerForTile = w.GetMethod("GetPlayerForTile", AnyStatic, null, new[] { typeof(int), typeof(int) }, null);
				_herb = w.GetMethod("IsHarvestableHerbWithSeed", AnyStatic, null, new[] { typeof(int), typeof(int), typeof(int) }, null);
				_xmas = w.GetMethod("dropXmasTree", AnyStatic, null, new[] { typeof(int), typeof(int), typeof(int) }, null);
				_npcSource = w.GetMethod("GetNPCSource_TileBreak", AnyStatic, null, new[] { typeof(int), typeof(int) }, null);
				if (_chests == null || _dressers == null || _campfire == null || _bottles == null || _platforms == null || _candles == null || _stalactite == null || _treeDrops == null || _playerForTile == null || _herb == null || _xmas == null || _npcSource == null)
				{
					Console.WriteLine("[TILE-DROPS] a WorldGen helper is missing; the tile drops stay managed");
					return false;
				}
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[TILE-DROPS] KillTile_GetItemDrops runs natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[TILE-DROPS] native tile drops unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int a, int b, int c, int d)
	{
		try
		{
			return Op2(op, a, b, c, d);
		}
		catch (Exception e)
		{
			// A managed exception must not cross the native frames: answer 0 and rethrow after the call, as vanilla's statement would have thrown.
			_pending ??= e;
			return op == 3 ? -1 : 0;
		}
	}

	private static Player PlayerFor(int x, int y) => (Player)_playerForTile.Invoke(null, new object[] { x, y });

	private static int Op2(int op, int a, int b, int c, int d)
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
		case 4: return Main.netMode;
		case 5: return Main.tenthAnniversaryWorld ? 1 : 0;
		case 6: return SpecialSeedFeatures.ShouldDropExtraWood ? 1 : 0;
		case 10: return (int)_chests.Invoke(null, new object[] { a, b, c });
		case 11: return (int)_dressers.Invoke(null, new object[] { a });
		case 12: return (int)_campfire.Invoke(null, new object[] { a });
		case 13: return (int)_bottles.Invoke(null, new object[] { a });
		case 14: return (int)_platforms.Invoke(null, new object[] { a });
		case 15: return (int)_candles.Invoke(null, new object[] { a });
		case 16: return (int)_stalactite.Invoke(null, new object[] { a, b, c });
		case 17: return Minecart.GetTrackItem(_tile);
		case 20: return PlayerFor(a, b).HasItem(c) ? 1 : 0;
		case 21:
		{
			object[] args = { a, b, _tile, false, false, c, d };
			_treeDrops.Invoke(null, args);
			_outs[0] = (bool)args[3] ? 1 : 0; _outs[1] = (bool)args[4] ? 1 : 0; _outs[2] = (int)args[5]; _outs[3] = (int)args[6];
			return 0;
		}
		case 23: return (bool)_herb.Invoke(null, new object[] { a, b, c }) ? 1 : 0;
		case 24: return PlayerFor(a, b).cordage ? 1 : 0;
		case 25: return PlayerFor(a, b).staffOfRegrowthBonus ? 1 : 0;
		case 26: _xmas.Invoke(null, new object[] { a, b, c }); return 0;
		case 27: TELogicSensor.Kill(a, b); return 0;
		case 28: PressurePlateHelper.DestroyPlate(new Point(a, b)); return 0;
		case 29: _tile.honey(honey: true); _tile.liquid = byte.MaxValue; return 0;
		case 30: return NPC.NewNPC((global::Terraria.DataStructures.IEntitySource)_npcSource.Invoke(null, new object[] { a, b }), a * 16 + 8, b * 16 + 15, c, 1);
		case 31:
		{
			Vector2 v = Main.npc[a].velocity;
			v.X = (float)b * 0.002f;
			v.Y = (float)c * 0.002f;
			Main.npc[a].velocity = v;
			Main.npc[a].netUpdate = true;
			return 0;
		}
		case 90: return _outs[a];
		default: return 0;
		}
	}

	/// The `KillTile_GetItemDrops` hook: true when the native body ran and the `out` values are set. False only after a native failure.
	public static bool TryNative(int x, int y, Tile tileCache, bool includeLarge, out int dropItem, out int dropItemStack, out int secondaryItem, out int secondaryItemStack, out bool noPrefix)
	{
		TileDropsRecord r;
		_pending = null;
		_tile = tileCache;
		int status;
		try
		{
			status = trs_tile_drops_run(x, y, tileCache.type, tileCache.frameX, tileCache.frameY, includeLarge ? 1 : 0, _opPtr, &r);
		}
		finally
		{
			_tile = null;
		}
		if (_pending != null)
		{
			Exception e = _pending;
			_pending = null;
			throw new InvalidOperationException("native KillTile_GetItemDrops: a host operation threw", e);
		}
		if (status != 0)
		{
			Console.WriteLine("[TILE-DROPS] native drops failed (status " + status + "); the tile drops stay managed from now on");
			_ready = 0;
			dropItem = 0; dropItemStack = 1; secondaryItem = 0; secondaryItemStack = 1; noPrefix = false;
			return false;
		}
		dropItem = r.DropItem; dropItemStack = r.DropItemStack; secondaryItem = r.SecondaryItem; secondaryItemStack = r.SecondaryItemStack; noPrefix = r.NoPrefix != 0;
		return true;
	}
}
