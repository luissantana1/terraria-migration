using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent.ObjectInteractions;
using Terraria.GameInput;
using Terraria.ID;
using Terraria.UI.Gamepad;

namespace Terraria.PortDiag;

// Plan 72, 10b-5: `Player.SmartInteractLookup` and the smart interact system run natively (`terraria_rs` `smart_interact`) over the native tile grid.
// This packs the player's values and rows and writes the statics the lookup leaves (`Main.SmartInteract*`, `TileInteraction*`).
internal static unsafe class SmartInteractBridge
{
	[StructLayout(LayoutKind.Sequential)]
	private struct Input
	{
		public int Facts, MaxX, MaxY, RangeX, RangeY, TargetX, TargetY;
		public float X, Y;
		public int Width, Height;
		public float MouseX, MouseY;
		public int GateX, GateY, GateW, GateH;
	}

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_smart_interact(Input* input, int* rows, int npcs, int projectiles, byte* kinds, int nKinds, int* tiles, int* output, int cap);

	private const int Head = 13;
	private static readonly int[] _out = new int[16384];
	private static readonly List<int> _rows = new List<int>();
	private static byte[] _kinds;
	private static bool _off;
	internal static long Calls, Showing;
	/// The harness's tile table; null reads the native grid.
	internal static int[] TestTiles;

	public static bool Live => !_off && PortDiagEnv.RustLive && (TestTiles != null || TileGridBridge.On);

	private static void AddRow(int index, Rectangle r) { _rows.Add(index); _rows.Add(r.X); _rows.Add(r.Y); _rows.Add(r.Width); _rows.Add(r.Height); }

	/// True when the lookup ran natively.
	internal static bool Run(Player p)
	{
		var i = new Input
		{
			MaxX = Main.maxTilesX, MaxY = Main.maxTilesY, RangeX = Player.tileRangeX, RangeY = Player.tileRangeY, TargetX = Player.tileTargetX, TargetY = Player.tileTargetY,
			X = p.position.X, Y = p.position.Y, Width = p.width, Height = p.height,
		};
		bool navigator = UILinkPointNavigator.InUse || (PlayerInput.UsingGamepad && Main.HoveringOverAnNPC), hints = PlayerInput.SettingsForUI.ShowGamepadHints;
		i.Facts = (navigator ? 1 : 0) | (hints ? 2 : 0) | (Main.SmartCursorIsUsed ? 4 : 0) | (Main.mouseItem.IsAir ? 0 : 8);
		_rows.Clear();
		int npcs = 0, projectiles = 0;
		if ((i.Facts & 6) != 0 && (i.Facts & 8) == 0)
		{
			Vector2 mouse = Main.ReverseGravitySupport(Main.MouseScreen) + Main.screenPosition;
			i.MouseX = mouse.X; i.MouseY = mouse.Y;
			if (PotionOfReturnHelper.TryGetGateHitbox(p, out Rectangle gate)) { i.Facts |= 16; i.GateX = gate.X; i.GateY = gate.Y; i.GateW = gate.Width; i.GateH = gate.Height; }
			if (WorldGen.InWorld(i.TargetX, i.TargetY, 10) && Main.tile[i.TargetX, i.TargetY] == null) i.Facts |= 32;
			if (p.HasItem(1293)) i.Facts |= 64;
			if (p.HasItem(949)) i.Facts |= 128;
			if (!Main.fastForwardTimeToDawn && (Main.netMode == 1 || Main.sundialCooldown == 0)) i.Facts |= 256;
			if (!Main.fastForwardTimeToDusk && (Main.netMode == 1 || Main.moondialCooldown == 0)) i.Facts |= 512;
			for (int k = 0; k < Main.maxNPCs; k++) { NPC n = Main.npc[k]; if (n.active && n.townNPC) { AddRow(k, n.Hitbox); npcs++; } }
			foreach (int k in p.GetListOfProjectilesToInteractWithHack()) { Projectile q = Main.projectile[k]; if (q.active) { AddRow(k, q.Hitbox); projectiles++; } }
			if (_kinds == null || _kinds.Length != TileID.Count) _kinds = new byte[TileID.Count];
			for (int k = 0; k < _kinds.Length; k++)
				_kinds[k] = (byte)((TileID.Sets.Campfires[k] ? 3 : Recipe.TileUsedInRecipes[k] || TileID.Sets.CountsAsWaterForCrafting[k] ? 1 : 0) | (TileID.Sets.DisableSmartInteract[k] ? 4 : 0));
			if (TestTiles == null) TileGridBridge.EnsureForReader();
		}
		else if (_kinds == null) _kinds = new byte[TileID.Count];
		int[] rows = _rows.ToArray();
		int status;
		fixed (int* r = rows) fixed (byte* k = _kinds) fixed (int* t = TestTiles) fixed (int* o = _out)
			status = trs_smart_interact(&i, r, npcs, projectiles, k, _kinds.Length, t, o, _out.Length);
		if (status < Head)
		{
			_off = true;
			Console.WriteLine("[SMART] native smart interact failed (status " + status + "); stays managed from now on");
			return false;
		}
		Calls++;
		Main.SmartInteractShowingGenuine = _out[0] != 0;
		Main.SmartInteractShowingFake = _out[1] != 0;
		Main.SmartInteractPotionOfReturn = _out[2] != 0;
		Main.SmartInteractNPC = _out[3];
		Main.SmartInteractProj = _out[4];
		Main.SmartInteractX = _out[5]; Main.SmartInteractY = _out[6];
		Main.TileInteractionLX = _out[7]; Main.TileInteractionLY = _out[8]; Main.TileInteractionHX = _out[9]; Main.TileInteractionHY = _out[10];
		Main.SmartInteractTileCoords.Clear();
		Main.SmartInteractTileCoordsSelected.Clear();
		int at = Head;
		for (int k = 0; k < _out[11]; k++, at += 2) Main.SmartInteractTileCoords.Add(new Point(_out[at], _out[at + 1]));
		for (int k = 0; k < _out[12]; k++, at += 2) Main.SmartInteractTileCoordsSelected.Add(new Point(_out[at], _out[at + 1]));
		if (_out[0] != 0) Showing++;
		return true;
	}
}
