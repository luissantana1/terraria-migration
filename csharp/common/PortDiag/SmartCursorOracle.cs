using System;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.GameContent.UI;

namespace Terraria.PortDiag;

// Plan 70 (8c1 part 7): the sim's SmartCursorLookup (rust/crates/terraria_rs/src/player/smart_cursor.rs) as an oracle check next to
// the managed one. With SIM_SNAPSHOT_SWEEP=1 every managed lookup at the player's smart cursor service (SVC_SMART_CURSOR, case
// 201011) is mirrored: the inputs are packed before the managed call, the native lookup runs on the native tile grid, and its
// outputs (showing, x, y, tile target, poundRelease, locked direction, continuity coordinates) are compared with the managed
// values afterwards. The managed lookup stays the active path; nothing here changes a managed value. Report:
// `[SIM] smart cursor compare: calls N, mismatches M`.
internal static unsafe class SmartCursorOracle
{
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	private struct NativeNpc { public int X, Y, Width, Height; public byte Active, R0, R1, R2; }

	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int ChestCb(int x, int y);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_smart_cursor_lookup(int* ints, float* floats, double* doubles, float* grap, int nGrap, int* peerI, float* peerF, int nPeer, NativeNpc* npcs, int nNpc, IntPtr chestCb, int* output);

	private static readonly FieldInfo LockedCont = typeof(SmartCursorHelper).GetField("_lockedContinuityCoords", BindingFlags.NonPublic | BindingFlags.Static);
	// Plan 70 8d2e part F (201012 retired): the chest query is the native store's answer when the store is on (flushed once per
	// lookup below), else the managed Chest.CanDestroyChest.
	private static readonly ChestCb Cb = (x, y) => ChestBridge.On ? ChestBridge.CanDestroyNative(x, y) : (Chest.CanDestroyChest(x, y) ? 1 : 0);
	private static long _showing, _calls, _mismatches, _unavailable, _managedThrows, _simErrors;
	private static readonly System.Collections.Generic.List<string> _first = new System.Collections.Generic.List<string>();
	private static int[] _out = new int[13];
	private static string _inputs;

	internal static bool On => SimSnapshotSweep.On;

	// Plan 72, 10b-5: the native lookup is the active one (`SmartCursorHelper.SmartCursorLookup`'s first statement, rewriter mode `town-smart-native`).
	// While a compare sweep runs the managed lookup stays active, as before.
	internal static long LiveCalls, LiveShowing;
	private static bool _liveOff;

	/// Runs the lookup natively and writes what the managed one writes. False: the managed body runs.
	internal static bool TryNative(Player p)
	{
		if (_liveOff || !PortDiagEnv.RustLive || On || !TileGridBridge.On) return false;
		Before(p);
		if (_inputs == null) { _liveOff = true; Console.WriteLine("[SMART] native smart cursor unavailable; stays managed from now on"); return false; }
		LiveCalls++;
		if (_out[0] != 0) LiveShowing++;
		Main.SmartCursorShowing = _out[0] != 0;
		Main.SmartCursorX = _out[1]; Main.SmartCursorY = _out[2];
		Player.tileTargetX = _out[3]; Player.tileTargetY = _out[4];
		p.poundRelease = _out[5] != 0;
		SetPoint(LockedDirField, _out[6], _out[7], _out[8], SmartCursorHelper.LockedDesiredDirection);
		SetPoint(LockedCont, _out[9], _out[10], _out[11], (Point?)LockedCont.GetValue(null));
		// The caller catches it and turns the smart cursor off, as it does for the managed lookup's exceptions.
		if (_out[12] != 0) throw new InvalidOperationException("smart cursor lookup: " + _out[12]);
		return true;
	}

	private static void SetPoint(FieldInfo f, int has, int x, int y, Point? now)
	{
		Point? v = has != 0 ? new Point(x, y) : (Point?)null;
		if (v != now) f.SetValue(null, v);
	}

	/// Packs the inputs and runs the native lookup. Call right before the managed `SmartCursorLookup(p)`.
	internal static void Before(Player p)
	{
		_inputs = null;
		if (!TileGridBridge.On) { _unavailable++; return; }
		TileGridBridge.EnsureForReader();
		int* ints = stackalloc int[45];
		float* floats = stackalloc float[6];
		double* doubles = stackalloc double[2];
		Item it = p.HeldItem;
		Item paint = p.FindPaintOrCoating();
		ints[0] = p.whoAmI; ints[1] = p.active ? 1 : 0; ints[2] = p.dead ? 1 : 0; ints[3] = p.width; ints[4] = p.height; ints[5] = p.direction;
		ints[6] = p.controlUseItem ? 1 : 0; ints[7] = p.poundRelease ? 1 : 0; ints[8] = p.ActuationRodLock ? 1 : 0; ints[9] = p.ActuationRodLockSetting ? 1 : 0;
		ints[10] = p.blockRange; ints[11] = Player.tileTargetX; ints[12] = Player.tileTargetY; ints[13] = Player.tileRangeX; ints[14] = Player.tileRangeY;
		ints[15] = it.type; ints[16] = it.createTile; ints[17] = it.createWall; ints[18] = it.tileWand; ints[19] = it.tileBoost; ints[20] = it.pick; ints[21] = it.axe; ints[22] = it.hammer; ints[23] = it.placeStyle;
		ints[24] = paint != null ? 1 : 0; ints[25] = paint != null ? paint.paint : 0; ints[26] = paint != null ? paint.paintCoating : 0;
		ints[27] = Main.maxTilesX; ints[28] = Main.maxTilesY; ints[29] = Main.netMode; ints[30] = Main.SmartCursorIsUsed ? 1 : 0;
		ints[31] = GameInput.PlayerInput.UsingGamepad ? 1 : 0; ints[32] = 0; ints[33] = Main.dayTime ? 1 : 0; ints[34] = Main.bloodMoon ? 1 : 0; ints[35] = Main.moonPhase;
		ints[36] = Main.raining ? 1 : 0; ints[37] = Main.remixWorld ? 1 : 0; ints[38] = Main.hardMode ? 1 : 0;
		ints[39] = Player.SmartCursorSettings.SmartAxeAfterPickaxe ? 1 : 0; ints[40] = Player.SmartCursorSettings.SmartBlocksEnabled ? 1 : 0;
		ints[41] = (int)WiresUI.Settings.ToolMode; ints[42] = Main.SmartCursorShowing ? 1 : 0; ints[43] = Main.SmartCursorX; ints[44] = Main.SmartCursorY;
		floats[0] = p.position.X; floats[1] = p.position.Y; floats[2] = p.gravDir; floats[3] = Main.MouseWorld.X; floats[4] = Main.MouseWorld.Y; floats[5] = Main.cloudAlpha;
		doubles[0] = Main.worldSurface; doubles[1] = Main.time;
		int nGrap = Math.Max(0, p.grapCount);
		float* grap = stackalloc float[Math.Max(1, nGrap) * 2];
		for (int i = 0; i < nGrap; i++) { Vector2 c = Main.projectile[p.grappling[i]].Center; grap[i * 2] = c.X; grap[i * 2 + 1] = c.Y; }
		int* peerI = stackalloc int[255 * 9];
		float* peerF = stackalloc float[255 * 2];
		for (int i = 0; i < 255; i++)
		{
			Player q = Main.player[i];
			peerI[i * 9] = q.active ? 1 : 0; peerI[i * 9 + 1] = q.dead ? 1 : 0; peerI[i * 9 + 2] = q.ghost ? 1 : 0;
			peerI[i * 9 + 3] = (int)q.position.X; peerI[i * 9 + 4] = (int)q.position.Y; peerI[i * 9 + 5] = q.width; peerI[i * 9 + 6] = q.height;
			peerI[i * 9 + 7] = q.HeldItem.pick; peerI[i * 9 + 8] = q.itemAnimation;
			peerF[i * 2] = q.Center.X; peerF[i * 2 + 1] = q.Center.Y;
		}
		int nNpc = Main.maxNPCs;
		NativeNpc* npcs = stackalloc NativeNpc[nNpc];
		for (int i = 0; i < nNpc; i++)
		{
			NPC n = Main.npc[i];
			npcs[i] = new NativeNpc { X = (int)n.position.X, Y = (int)n.position.Y, Width = n.width, Height = n.height, Active = n.active ? (byte)1 : (byte)0 };
		}
		if (ChestBridge.On) ChestBridge.BeforeNative();
		fixed (int* o = _out)
		{
			int status = trs_smart_cursor_lookup(ints, floats, doubles, grap, nGrap, peerI, peerF, 255, npcs, nNpc, Marshal.GetFunctionPointerForDelegate(Cb), o);
			if (status != 0) { _unavailable++; return; }
		}
		_inputs = "item " + it.type + " mouse " + (int)Main.MouseWorld.X + "," + (int)Main.MouseWorld.Y;
	}

	/// Compares the native outputs with the managed values; `threw` = the managed lookup threw (it is caught by its caller).
	internal static void After(bool threw)
	{
		if (_inputs == null) return;
		_calls++;
		if (threw) _managedThrows++;
		if (Main.SmartCursorShowing) _showing++;
		if (_out[12] != 0) _simErrors++;
		Point? dir = SmartCursorHelper.LockedDesiredDirection;
		Point? cont = (Point?)LockedCont.GetValue(null);
		bool same = (_out[0] != 0) == Main.SmartCursorShowing && _out[1] == Main.SmartCursorX && _out[2] == Main.SmartCursorY
			&& _out[3] == Player.tileTargetX && _out[4] == Player.tileTargetY
			&& (_out[6] != 0) == dir.HasValue && (!dir.HasValue || (_out[7] == dir.Value.X && _out[8] == dir.Value.Y))
			&& (_out[9] != 0) == cont.HasValue && (!cont.HasValue || (_out[10] == cont.Value.X && _out[11] == cont.Value.Y))
			&& (_out[12] != 0) == threw;
		if (same) return;
		_mismatches++;
		if (_first.Count < 4)
			_first.Add("tick " + SimHost.Tick + " " + _inputs + ": sim show=" + _out[0] + " x=" + _out[1] + " y=" + _out[2] + " tt=" + _out[3] + "," + _out[4] + " err=" + _out[12]
				+ " managed show=" + (Main.SmartCursorShowing ? 1 : 0) + " x=" + Main.SmartCursorX + " y=" + Main.SmartCursorY + " tt=" + Player.tileTargetX + "," + Player.tileTargetY + " threw=" + threw);
	}

	private static readonly int[] DriveItems = { 0, 1, 10, 579, 7, 2, 3, 30, 94, 8, 62, 4349, 27, 4851, 222, 3222, 307, 309, 205, 1100, 1071, 1072, 540, 1828, 3746, 2340, 2492, 4049, 510, 849, 3620, 509, 3625, 213, 4 };
	private static readonly FieldInfo LockedDirField = typeof(SmartCursorHelper).GetField("_lockedDesiredDirection", BindingFlags.NonPublic | BindingFlags.Static);
	private static long _driven;

	/// SMART_CURSOR_DRIVE=1: the server has no local player, so the managed lookup never runs there. Each tick this runs the managed
	/// lookup and the native one on the first active player in the real world with a cycling held item, a pseudo-random mouse
	/// position within 20 tiles and the smart axe / smart blocks options alternating; held item, mouse, controls and the player's
	/// poundRelease are restored. The cursor outputs and the locked direction are left as the lookup set them (both sides keep their
	/// own copy of the locked direction, so a restore would split them), so the snapshot read-back stays self-consistent.
	internal static void Drive()
	{
		if (!On || Environment.GetEnvironmentVariable("SMART_CURSOR_DRIVE") != "1") return;
		Player p = null;
		for (int i = 0; i < 255; i++) if (Main.player[i].active) { p = Main.player[i]; break; }
		if (p == null) return;
		long tick = ++_driven;
		var rnd = new Random((int)tick * 7919);
		int itemType = DriveItems[(int)(tick % DriveItems.Length)];
		Item saved = p.inventory[p.selectedItem].Clone();
		bool savedUse = p.controlUseItem, savedWanted = Main.SmartCursorWanted_Mouse, savedAxe = Player.SmartCursorSettings.SmartAxeAfterPickaxe, savedBlocks = Player.SmartCursorSettings.SmartBlocksEnabled;
		int savedMx = Main.mouseX, savedMy = Main.mouseY, savedTx = Player.tileTargetX, savedTy = Player.tileTargetY;
		Vector2 savedScreen = Main.screenPosition;
		bool savedPound = p.poundRelease;
		try
		{
			p.inventory[p.selectedItem].SetDefaults(itemType);
			p.controlUseItem = (tick % 5) != 0;
			Main.SmartCursorWanted_Mouse = (tick % 11) != 0;
			Player.SmartCursorSettings.SmartAxeAfterPickaxe = (tick % 3) == 0;
			Player.SmartCursorSettings.SmartBlocksEnabled = (tick % 2) == 0;
			Main.screenPosition = Vector2.Zero;
			Main.mouseX = (int)(p.Center.X + rnd.Next(-320, 321));
			Main.mouseY = (int)(p.Center.Y + rnd.Next(-320, 321));
			Vector2 m = Main.MouseWorld;
			Player.tileTargetX = (int)(m.X / 16f);
			Player.tileTargetY = (int)(m.Y / 16f);
			Before(p);
			bool threw = false;
			try { SmartCursorHelper.SmartCursorLookup(p); } catch { threw = true; }
			After(threw);
		}
		finally
		{
			p.inventory[p.selectedItem] = saved;
			p.controlUseItem = savedUse;
			Main.SmartCursorWanted_Mouse = savedWanted;
			Player.SmartCursorSettings.SmartAxeAfterPickaxe = savedAxe;
			Player.SmartCursorSettings.SmartBlocksEnabled = savedBlocks;
			Main.mouseX = savedMx; Main.mouseY = savedMy; Main.screenPosition = savedScreen;
			Player.tileTargetX = savedTx; Player.tileTargetY = savedTy;
			p.poundRelease = savedPound;
		}
	}

	internal static void Report()
	{
		if (!On) return;
		Console.WriteLine("[SIM] smart cursor compare: calls " + _calls + ", showing " + _showing + ", mismatches " + _mismatches + ", unavailable " + _unavailable + ", managed throws " + _managedThrows + (_first.Count == 0 ? "" : "; first: " + string.Join(" | ", _first)));
	}
}
