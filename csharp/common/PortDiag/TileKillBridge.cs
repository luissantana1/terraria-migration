using System;
using System.Reflection;
using System.Runtime.InteropServices;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Tile_Entities;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-9h1: `WorldGen.KillTile` runs natively (`terraria_rs` `tile_kill`), with its recursion into neighbouring tiles. The host operations are
// 9c's (`TilePlaceBridge.Op2`: the tile reads and setter writes, the content sets, `Main.rand`) plus ops 200-225 for the managed helpers `KillTile`
// calls in place; the private ones (`AttemptFossilShattering`, `ShakeTree`, `KillTile_DropBait`, `GetProjectileSource_TileBreak`, `stopDrops`) through
// delegates made once by reflection. The rewriter mode `tile-kill-native` makes the first statement of `KillTile` a call here under `Live`; while a
// world is generated or loaded, with RUST_LIVE off, or when the library fails, the managed body runs unchanged. A managed exception inside an op
// turns the later ops into no-ops and is rethrown once the native call returns.
internal static unsafe class TileKillBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int* a, int n);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_kill_tile(int i, int j, int fail, int effectOnly, int noItem, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_can_kill_tile(int i, int j, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_can_kill_tile_ctx(int i, int j, int mowing, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_wire_tool(int i, int j, int kind, int place, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_actuate(int i, int j, IntPtr host);

	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	internal static long Calls;
	private static Exception _pending;

	private static Action<int, int, Tile, bool> _fossil;
	private static Action<int, int> _shakeTree;
	private static Action<int, int, Tile> _dropBait;
	private static Func<int, int, EntitySource_TileBreak> _projSource;
	private static FieldInfo _stopDrops;
	private static Func<int, Tile, bool, bool> _reasonEarly;
	private static Action<int, int> _reActive, _deActive;
	internal static long CallsCanKill, CallsWire;

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				const BindingFlags S = BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public;
				_fossil = (Action<int, int, Tile, bool>)Delegate.CreateDelegate(typeof(Action<int, int, Tile, bool>), typeof(WorldGen).GetMethod("AttemptFossilShattering", S));
				_shakeTree = (Action<int, int>)Delegate.CreateDelegate(typeof(Action<int, int>), typeof(WorldGen).GetMethod("ShakeTree", S, null, new[] { typeof(int), typeof(int) }, null));
				_dropBait = (Action<int, int, Tile>)Delegate.CreateDelegate(typeof(Action<int, int, Tile>), typeof(WorldGen).GetMethod("KillTile_DropBait", S));
				_projSource = (Func<int, int, EntitySource_TileBreak>)Delegate.CreateDelegate(typeof(Func<int, int, EntitySource_TileBreak>), typeof(WorldGen).GetMethod("GetProjectileSource_TileBreak", S));
				_stopDrops = typeof(WorldGen).GetField("stopDrops", S);
				_reasonEarly = (Func<int, Tile, bool, bool>)Delegate.CreateDelegate(typeof(Func<int, Tile, bool, bool>), typeof(WorldGen).GetMethod("CheckTileBreakability_HasReasonToReturnEarly", S));
				_reActive = (Action<int, int>)Delegate.CreateDelegate(typeof(Action<int, int>), typeof(Wiring).GetMethod("ReActive", S));
				_deActive = (Action<int, int>)Delegate.CreateDelegate(typeof(Action<int, int>), typeof(Wiring).GetMethod("DeActive", S));
				if (_stopDrops == null) throw new MissingFieldException("WorldGen.stopDrops");
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[TILE-KILL] WorldGen.KillTile runs natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[TILE-KILL] native KillTile unavailable, stays managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Op(int op, int* a, int n)
	{
		if (_pending != null) return 0;
		try
		{
			return op >= 200 && op < 300 ? Op3(op, a) : TilePlaceBridge.Op2(op, a, n);
		}
		catch (Exception e)
		{
			_pending = e;
			return 0;
		}
	}

	private static bool TeDrop(int type, int x, int y)
	{
		bool dropped;
		switch (type)
		{
		case 395: { if (!TileEntity.TryGetAt<TEItemFrame>(x, y, out var r) || r.item.stack <= 0) return false; r.DropItem(); dropped = true; break; }
		case 698: { if (!TileEntity.TryGetAt<TEDeadCellsDisplayJar>(x, y, out var r) || r.item.stack <= 0) return false; r.DropItem(); dropped = true; break; }
		case 471: { if (!TileEntity.TryGetAt<TEWeaponsRack>(x, y, out var r) || r.item.stack <= 0) return false; r.DropItem(); dropped = true; break; }
		case 520: { if (!TileEntity.TryGetAt<TEFoodPlatter>(x, y, out var r) || r.item.stack <= 0) return false; r.DropItem(); dropped = true; break; }
		default: return false;
		}
		if (dropped && Main.netMode != 2) Main.LocalPlayer.InterruptItemUsageIfOverTile(type);
		return dropped;
	}

	private static int Op3(int op, int* a)
	{
		switch (op)
		{
		case 200:
			switch (a[0])
			{
			case 1: return WorldGen.isGeneratingOrLoadingWorld ? 1 : 0;
			case 2: return (bool)_stopDrops.GetValue(null) ? 1 : 0;
			case 3: return Main.dedServ ? 1 : 0;
			case 4: return Main.gameMenu ? 1 : 0;
			case 5: return Main.netMode;
			case 6: return Main.getGoodWorld ? 1 : 0;
			case 7: return Main.remixWorld ? 1 : 0;
			case 8: return Main.drunkWorld ? 1 : 0;
			case 9: return Main.UnderworldLayer;
			case 10: return Main.maxTilesX;
			case 11: return Main.maxTilesY;
			default: throw new InvalidOperationException("unknown value " + a[0]);
			}
		case 201: return WorldGen.CheckTileBreakability(a[0], a[1]);
		case 202: return FixExploitManEaters.SpotProtected(a[0], a[1]) ? 1 : 0;
		case 203: Item.NewItem(WorldGen.GetItemSource_FromTileBreak(a[0], a[1]), a[0] * 16, a[1] * 16, 16, 16, a[2], a[3], noBroadcast: false, a[4]); return 0;
		case 204: return a[0] == 0 ? Item.headType[a[1]] : a[0] == 1 ? Item.bodyType[a[1]] : Item.legType[a[1]];
		case 205: return TeDrop(a[0], a[1], a[2]) ? 1 : 0;
		case 206: if (TileEntity.TryGetAt<TELeashedEntityAnchorWithItem>(a[0], a[1], out var leash)) leash.DropItemForTileBreak(); return 0;
		case 207: return WorldGen.CheckTileBreakability2_ShouldTileSurvive(a[0], a[1]) ? 1 : 0;
		case 208: return WorldGen.KillTile_GetTileDustAmount(a[2] != 0, Main.tile[a[0], a[1]]);
		case 209: return WorldGen.KillTile_MakeTileDust(a[0], a[1], Main.tile[a[0], a[1]]);
		case 210: _fossil(a[0], a[1], Main.tile[a[0], a[1]], a[2] != 0); return 0;
		case 211: _shakeTree(a[0], a[1]); return 0;
		case 212: WorldGen.SquareTileFrame(a[0], a[1]); return 0;
		case 213: return WorldGen.SolidTile(a[0], a[1]) ? 1 : 0;
		case 214: NetMessage.TrySendData(17, -1, -1, null, a[0], a[1], a[2]); return 0;
		case 215:
		{
			int p = Projectile.NewProjectile(_projSource(a[0], a[1]), a[0] * 16 + 8, a[1] * 16 + 8, 0f, 0.41f, a[2], a[3], 0f, Main.myPlayer);
			if (a[4] != 0) Main.projectile[p].netUpdate = true;
			return 0;
		}
		case 216: { Tile t = Main.tile[a[0], a[1]]; _dropBait(a[0], a[1], t); WorldGen.KillTile_DropItems(a[0], a[1], t); return 0; }
		case 217:
			switch (a[0])
			{
			case 520: TileEntityType<TEFoodPlatter>.Kill(a[1], a[2]); break;
			case 423: TELogicSensor.Kill(a[1], a[2]); break;
			case 723: TEKiteAnchor.Kill(a[1], a[2]); break;
			case 724: TECritterAnchor.Kill(a[1], a[2]); break;
			}
			return 0;
		case 218: AchievementsHelper.NotifyTileDestroyed(Main.player[Main.myPlayer], (ushort)a[0]); return 0;
		case 219:
		{
			Tile t = Main.tile[a[0], a[1]];
			t.active(active: false);
			t.halfBrick(halfBrick: false);
			t.frameX = -1;
			t.frameY = -1;
			t.ClearBlockPaintAndCoating();
			t.frameNumber(0);
			return 0;
		}
		case 220:
		{
			Tile t = Main.tile[a[0], a[1]];
			if (a[2] != 0) { t.lava(lava: true); t.liquid = 128; }
			else { t.liquidType(0); t.liquid = 64; }
			return 0;
		}
		case 221: Wiring.PokeLogicGate(a[0], a[1]); return 0;
		case 222: WorldGen.SquareWallFrame(a[0], a[1]); return 0;
		case 223: { Tile t = Main.tile[a[0], a[1]]; t.type = 0; t.inActive(inActive: false); return 0; }
		case 224: WorldGen.CheckExploitDestroyQueue(); return 0;
		case 225: return (a[0] == 1 ? TileID.Sets.IsShakeable[a[1]] : a[0] == 2 ? TileID.Sets.Ices[a[1]] : TileID.Sets.Boulders[a[1]]) ? 1 : 0;
		case 226: return WorldGen.CheckBoulderChest(a[0], a[1]) ? 1 : 0;
		case 227: return WorldGen.IsLockedDoor(Main.tile[a[0], a[1]]) ? 1 : 0;
		case 228: return _reasonEarly(a[0], Main.tile[a[1], a[2]], true) ? 1 : 0;
		case 229: return Chest.CanDestroyChest(a[0], a[1]) ? 1 : 0;
		case 230:
		{
			Tile t = Main.tile[a[0], a[1]];
			return (a[2] switch { 0 => t.wire(), 1 => t.wire2(), 2 => t.wire3(), 3 => t.wire4(), _ => t.actuator() }) ? 1 : 0;
		}
		case 231:
		{
			Tile t = Main.tile[a[0], a[1]]; bool v = a[3] != 0;
			switch (a[2]) { case 0: t.wire(wire: v); break; case 1: t.wire2(wire2: v); break; case 2: t.wire3(wire3: v); break; case 3: t.wire4(wire4: v); break; default: t.actuator(actuator: v); break; }
			return 0;
		}
		case 232: Terraria.Audio.SoundEngine.PlaySound(0, a[0] * 16, a[1] * 16); return 0;
		case 233: Dust.NewDust(new Microsoft.Xna.Framework.Vector2(a[0] * 16, a[1] * 16), 16, 16, 50); return 0;
		case 234: return Main.tile[a[0], a[1]].inActive() ? 1 : 0;
		case 235: _reActive(a[0], a[1]); return 0;
		case 236: _deActive(a[0], a[1]); return 0;
		default: throw new InvalidOperationException("unknown KillTile op " + op);
		}
	}

	private delegate int Call(IntPtr host);

	// One native call that returns a value (-2 refused, -3 failed); rethrows a host exception.
	private static int RunValue(Call call)
	{
		Exception saved = _pending;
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
			_pending = saved;
		}
		if (e != null) throw new InvalidOperationException("native tile tool: a host operation threw", e);
		if (r == -3) { Console.WriteLine("[TILE-KILL] a native tile tool failed; the tile tools stay managed from now on"); _ready = 0; }
		return r;
	}

	/// The `CanKillTile(i, j, out blockDamaged)` hook.
	public static bool TryCanKillTile(int i, int j, out bool result, out bool blockDamaged)
	{
		CallsCanKill++;
		int r = RunValue(h => trs_can_kill_tile(i, j, h));
		result = r >= 0 && (r & 1) != 0;
		blockDamaged = r >= 0 && (r & 2) != 0;
		return r >= 0;
	}

	/// The `CanKillTile(i, j, context)` hook.
	public static bool TryCanKillTileCtx(int i, int j, WorldGen.SpecialKillTileContext context, out bool result)
	{
		CallsCanKill++;
		int r = RunValue(h => trs_can_kill_tile_ctx(i, j, context == WorldGen.SpecialKillTileContext.MowingTheGrass ? 1 : 0, h));
		result = r == 1;
		return r >= 0;
	}

	/// The wire tool hooks: `kind` 0..3 the wires, 4 the actuator; `place` for Place*.
	public static bool TryWireTool(int kind, bool place, int i, int j, out bool result)
	{
		CallsWire++;
		int r = RunValue(h => trs_wire_tool(i, j, kind, place ? 1 : 0, h));
		result = r == 1;
		return r >= 0;
	}

	/// The `Wiring.Actuate` hook.
	public static bool TryActuate(int i, int j, out bool result)
	{
		CallsWire++;
		int r = RunValue(h => trs_actuate(i, j, h));
		result = r == 1;
		return r >= 0;
	}

	/// The `KillTile` hook: true when the native body ran.
	public static bool TryKillTile(int i, int j, bool fail, bool effectOnly, bool noItem)
	{
		if (WorldGen.isGeneratingOrLoadingWorld) return false;
		Exception saved = _pending;
		_pending = null;
		int status;
		Exception e;
		try
		{
			status = trs_kill_tile(i, j, fail ? 1 : 0, effectOnly ? 1 : 0, noItem ? 1 : 0, _opPtr);
			e = _pending;
		}
		finally
		{
			_pending = saved;
		}
		Calls++;
		if (e != null) throw new InvalidOperationException("native KillTile: a host operation threw", e);
		if (status == 1) { Console.WriteLine("[TILE-KILL] native call refused; managed body runs"); return false; }
		if (status != 0) { Console.WriteLine("[TILE-KILL] native KillTile failed (status " + status + "); it stays managed from now on"); _ready = 0; }
		return true;
	}
}
