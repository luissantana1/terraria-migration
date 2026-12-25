// Plan 75, 15b-1: a test scene for wiring and logic sensors, built and played by vanilla's code for the native code to repeat.
//   STATE_SCENE=wires (with STATE_DUMP): in the loaded world the scene is built, the state is written, the calls are made, and after each group of
//   calls the state is written again. DIR/calls.txt has the calls; `trs_game`'s game_calls_check makes the same ones and compares.
// A line: kind, four numbers, then what vanilla has after the call: a hash of `Main.rand`, a hash of the tiles around, `throws` if it threw.
//   T x y w h  Wiring.TripWire     S x y  Wiring.HitSwitch     M n  n times UpdateMech     E n  n rounds of the logic sensors     D day  Main.dayTime
//   O mode  the Grand Design's mode     G x y x y  Wiring.MassWireOperation
//   N n x y  NPC.NewNPC     W  the state is written
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Terraria.DataStructures;
using Terraria.GameContent.Tile_Entities;
using Terraria.ID;
using Terraria.ObjectData;
using Terraria.Utilities;

namespace Terraria.PortDiag;

internal static class StateScene
{
	internal static readonly string Name = Environment.GetEnvironmentVariable("STATE_SCENE");
	/// The scenes that start in a loaded world, and need no states from before.
	internal static bool Loaded => Name is "living" or "playing" or "wires";
	private const int Left = 400, Top = 60, Cell = 9, Columns = 110;
	private static readonly FieldInfo Inext = Field("inext"), Seeds = Field("SeedArray");
	private static readonly Action<int, int, int, int> Trip = (Action<int, int, int, int>)Delegate.CreateDelegate(typeof(Action<int, int, int, int>), typeof(Wiring).GetMethod("TripWire", BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Static));
	private static readonly Action Start = Of("UpdateStart"), End = Of("UpdateEnd");
	private static Action Of(string n) => (Action)Delegate.CreateDelegate(typeof(Action), typeof(TileEntity).GetMethod(n, BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Static));
	private static List<string> _lines;
	// Where the scene is, for a call that does not come back: DIR/at.txt.
	private static string _at { set => File.WriteAllText(_atFile, value); }
	private static string _atFile;
	private static readonly List<int> _skipped = new List<int>();
	// The scene's own choices; `Main.rand` belongs to the game.
	private static readonly Random Dice = new Random(int.Parse(Environment.GetEnvironmentVariable("STATE_SEED") ?? "12345"));

	private static FieldInfo Field(string n) => typeof(UnifiedRandom).GetFields(BindingFlags.NonPublic | BindingFlags.Public | BindingFlags.Instance).First(f => f.Name.TrimStart('_').Equals(n, StringComparison.OrdinalIgnoreCase));

	internal static void Play(string dir, Player who, Action write)
	{
		_lines = new List<string>(); _atFile = Path.Combine(dir, "at.txt");
		// As on a server with one character in the world, where wires are vanilla's own.
		Main.gameMenu = false; Main.netMode = 2; Main.myPlayer = 255;
		Main.player[0] = who; who.whoAmI = 0; who.active = true; who.dead = false;
		var cells = Furniture(out int rows);
		var gates = Gates(Top + rows * Cell + 10);
		var sensors = Sensors(Top + rows * Cell + 70);
		Pumps(Top + rows * Cell + 95, out List<int[]> pumps);
		var doors = Doors(Top + rows * Cell + 130);
		Player p = Main.player.First(q => q.active);
		p.inventory[20].SetDefaults(530); p.inventory[20].stack = 300; p.inventory[21].SetDefaults(849); p.inventory[21].stack = 60;
		Wiring.ClearAll();
		write();
		// Every piece of furniture twice, on and off again, in groups.
		foreach (var part in cells.Select((c, i) => (c, i)).GroupBy(x => x.i * 3 / cells.Count, x => x.c))
		{
			foreach (var c in part) for (int k = 0; k < 2; k++) Call('T', c[0], c[1], c[2], c[3]);
			Call('M', 3, 0, 0, 0);
			Written(write);
		}
		foreach (var c in gates) Call('T', c[0], c[1], 1, 1);
		Call('M', 5, 0, 0, 0);
		Written(write);
		foreach (var c in doors) for (int k = 0; k < 2; k++) Call('T', c[0], c[1], 1, 1);
		foreach (int mode in new[] { 1, 2 | 16, 4 | 8, 1 | 32, 2 | 4 | 8 | 16 | 32, 15 }) { Call('O', mode, 0, 0, 0); int x = Left + 60 * (mode % 7), y = Top + rows * Cell + 12; Call('G', x, y, x + 45, y + 30); Call('G', x + 40, y + 35, x + 4, y + 3); }
		foreach (int n in new[] { 17, 18, 22, 37, 54, 107, 142, 368, 441, 453, 637, 638, 656, 663, 670, 684, 46, 1, 50 }) Call('N', n, (Left + 20) * 16, (Top + rows * Cell + 98) * 16, 0);
		foreach (var c in pumps) Call(c.Length > 2 ? 'T' : 'S', c[0], c[1], 2, 2);
		for (int k = 0; k < 4; k++) { Call('D', k & 1, 0, 0, 0); Call('E', 3, sensors[0], sensors[1], 0); Call('M', 40, 0, 0, 0); }
		Written(write);
		File.WriteAllLines(Path.Combine(dir, "calls.txt"), _lines);
		Console.WriteLine("[SCENE] " + cells.Count + " pieces of furniture in " + rows + " rows, " + _lines.Count + " calls; not placeable: " + string.Join(" ", _skipped));
	}

	/// For the other scenes: the calls so far, a hash of `Main.rand`, a hash of the tiles around a place.
	internal static void Begin(string dir) { _lines = new List<string>(); _atFile = Path.Combine(dir, "at.txt"); }
	internal static List<string> Lines => _lines;
	internal static string Now { set => _at = value; }
	internal static ulong Random()
	{
		ulong r = 14695981039346656037UL + (ulong)Convert.ToInt64(Inext.GetValue(Main.rand));
		foreach (int s in (int[])Seeds.GetValue(Main.rand)) r = (r ^ (uint)s) * 1099511628211UL;
		return r;
	}
	internal static ulong Tiles(int a, int b)
	{
		ulong t = 14695981039346656037UL;
		for (int x = Math.Max(a - 12, 0); x < Math.Min(a + 18, Main.maxTilesX); x++)
			for (int y = Math.Max(b - 12, 0); y < Math.Min(b + 18, Main.maxTilesY); y++)
			{
				Tile o = Main.tile[x, y];
				foreach (uint v in new[] { o.type, o.wall, (uint)(ushort)o.frameX, (uint)(ushort)o.frameY, o.liquid, (uint)(ushort)o.sTileHeader, o.bTileHeader }) t = (t ^ v) * 1099511628211UL;
			}
		return t;
	}

	private static void Written(Action write) { _lines.Add("W 0 0 0 0"); write(); }

	private static void Call(char kind, int a, int b, int c, int d)
	{
		string end = ""; _at = $"{kind} {a} {b} {c} {d}";
		try
		{
			switch (kind)
			{
				case 'T': Trip(a, b, c, d); break;
				case 'S': Wiring.HitSwitch(a, b); break;
				case 'M': for (int i = 0; i < a; i++) Wiring.UpdateMech(); break;
				case 'N': NPC.NewNPC(new EntitySource_Wiring(0, 0), b, c, a); break;
				case 'O': Terraria.GameContent.UI.WiresUI.Settings.ToolMode = (Terraria.GameContent.UI.WiresUI.Settings.MultiToolMode)a; break;
				case 'G': Wiring.MassWireOperation(new Microsoft.Xna.Framework.Point(a, b), new Microsoft.Xna.Framework.Point(c, d), Main.player.First(q => q.active)); break;
				case 'D': Main.dayTime = a != 0; break;
				case 'E':
					for (int i = 0; i < a; i++)
					{
						Start();
						foreach (TELogicSensor s in TileEntity.ByID.Values.OfType<TELogicSensor>()) s.Update();
						End();
					}
					break;
			}
		}
		catch (Exception e) { end = " throws " + e.GetType().Name; }
		ulong r = 14695981039346656037UL + (ulong)Convert.ToInt64(Inext.GetValue(Main.rand));
		foreach (int s in (int[])Seeds.GetValue(Main.rand)) r = (r ^ (uint)s) * 1099511628211UL;
		ulong t = 14695981039346656037UL;
		if (kind is 'T' or 'S')
			for (int x = a - 12; x < a + 18; x++)
				for (int y = b - 12; y < b + 18; y++)
				{
					Tile o = Main.tile[x, y];
					foreach (uint v in new[] { o.type, o.wall, (uint)(ushort)o.frameX, (uint)(ushort)o.frameY, o.liquid, (uint)(ushort)o.sTileHeader, o.bTileHeader }) t = (t ^ v) * 1099511628211UL;
				}
		_lines.Add($"{kind} {a} {b} {c} {d} {r:x} {t:x}{end}");
	}

	private static Tile At(int x, int y) => Main.tile[x, y] ?? (Main.tile[x, y] = new Tile());

	private static void Clear(int left, int top, int width, int height, ushort wall)
	{
		for (int x = left; x < left + width; x++) for (int y = top; y < top + height; y++) { Tile t = At(x, y); t.ClearEverything(); t.wall = wall; }
	}

	/// One of everything that can be placed, in a room of its own with a floor, a ceiling and a wall behind, red wire on every tile of it.
	private static List<int[]> Furniture(out int rows)
	{
		var want = new List<(int type, int style)>();
		for (int t = 0; t < TileID.Count; t++)
		{
			int styles = t == 105 ? 82 : t == 137 ? 9 : t is 10 or 11 or 4 or 33 or 93 or 100 or 34 or 42 or 92 or 95 or 207 or 209 or 142 or 143 or 139 or 410 or 480 or 509 or 657 or 658 or 720 or 721 or 725 or 733 ? 4 : 1; // A style that does not exist can send its frame check (WorldGen.Check6x3) around forever.
			if (Main.tileFrameImportant[t] || t is 130 or 131 or 209 or 137 or 141 or 210 or 419 or 445 or 421 or 422 or 546 or 557) for (int s = 0; s < styles; s++) want.Add((t, s));
		}
		rows = (want.Count + Columns - 1) / Columns;
		Clear(Left - 5, Top - 5, Columns * Cell + 10, rows * Cell + 10, 1);
		var cells = new List<int[]>();
		for (int k = 0; k < want.Count; k++)
		{
			int left = Left + k % Columns * Cell, top = Top + k / Columns * Cell;
			for (int x = left; x < left + Cell - 1; x++) foreach (int y in new[] { top, top + Cell - 2 }) { Tile t = At(x, y); t.active(true); t.type = 1; }
		}
		WorldGen.RangeFrame(Left - 4, Top - 4, Left + Columns * Cell, Top + rows * Cell);
		for (int k = 0; k < want.Count; k++)
		{
			int left = Left + k % Columns * Cell, top = Top + k / Columns * Cell; var (type, style) = want[k]; _at = type + "/" + style;
			bool placed = false;
			for (int y = top + Cell - 3; y > top && !placed; y--)
			{
				try { WorldGen.PlaceObject(left + 3, y, type, mute: true, style); placed = At(left + 3, y).active() && At(left + 3, y).type == type; if (!placed) placed = WorldGen.PlaceTile(left + 3, y, type, mute: true, forced: false, -1, style) && At(left + 3, y).type == type; }
				catch (Exception) { }
			}
			// What vanilla does not place is not made up: broken furniture can send its frame checks around forever.
			if (!placed) { if (style == 0) _skipped.Add(type); continue; }
			int[] c = null;
			for (int x = left; x < left + Cell - 1; x++) for (int y = top + 1; y < top + Cell - 2; y++) if (At(x, y).active()) { At(x, y).wire(true); c ??= new[] { x, y, 1, 1 }; }
			if (c != null) cells.Add(c);
		}
		return cells;
	}

	/// Doors between floor and ceiling, facing both ways when they open, and candles on tables.
	private static List<int[]> Doors(int top)
	{
		var calls = new List<int[]>();
		Clear(Left - 5, top - 5, 260, 20, 1);
		for (int x = Left - 4; x < Left + 250; x++) foreach (int y in new[] { top, top + 4 }) { Tile t = At(x, y); t.active(true); t.type = 1; }
		int at = Left;
		for (int s = 0; s < 40; s++, at += 5)
		{
			_at = "door " + s;
			WorldGen.PlaceObject(at, top + 1, 10, mute: true, s % 20);
			if (!At(at, top + 2).active()) continue;
			if (s >= 20) { Tile w = At(at + 1, top + 2); w.active(true); w.type = 1; }
			At(at, top + 2).wire(true); calls.Add(new[] { at, top + 2 });
		}
		foreach (int type in new[] { 33, 49, 174, 372, 646, 50, 103, 13 })
		{
			Tile t = At(at, top + 3); t.active(true); t.type = 19; t.frameX = 90;
			WorldGen.PlaceObject(at, top + 2, type, mute: true);
			if (At(at, top + 2).active()) { At(at, top + 2).wire(true); calls.Add(new[] { at, top + 2 }); }
			at += 4;
		}
		// Trapdoors between two blocks, tall gates between floor and ceiling.
		int low = top + 14;
		Clear(Left - 5, low - 6, 120, 20, 1);
		for (int k = 0; k < 6; k++)
		{
			int x = Left + k * 12;
			for (int i = x; i < x + 10; i++) foreach (int y in new[] { low, low + 6 }) { Tile t = At(i, y); t.active(true); t.type = 1; }
			foreach (int i in new[] { x, x + 1, x + 4, x + 5 }) { Tile t = At(i, low + 3); t.active(true); t.type = 1; }
			WorldGen.PlaceObject(x + 2, low + 3, 387, mute: true);
			WorldGen.PlaceObject(x + 7, low + 1, 388, mute: true);
			foreach (var (i, j) in new[] { (x + 2, low + 3), (x + 7, low + 3) }) if (At(i, j).active()) { At(i, j).wire(true); calls.Add(new[] { i, j }); }
		}
		Console.WriteLine("[SCENE] trapdoors and tall gates: " + calls.Count(c => At(c[0], c[1]).type is 387 or 388));
		Console.WriteLine("[SCENE] doors and candles: " + calls.Count);
		return calls;
	}

	/// Fields of wires in all colours with lamps, gates, junction boxes, pixel boxes, torches, lamps and blocks with actuators on them.
	private static List<int[]> Gates(int top)
	{
		var calls = new List<int[]>();
		for (int f = 0; f < 8; f++)
		{
			int left = Left + f * 60;
			Clear(left - 3, top - 3, 56, 46, 0);
			for (int x = left; x < left + 50; x++)
				for (int y = top; y < top + 40; y++)
				{
					Tile t = At(x, y); int d = Dice.Next(100), wires = f % 2 == 0 ? 45 : 70;
					if (Dice.Next(100) < wires) t.wire(true);
					if (Dice.Next(100) < wires - 20) t.wire2(true);
					if (Dice.Next(100) < wires - 25) t.wire3(true);
					if (Dice.Next(100) < wires - 30) t.wire4(true);
					if (d < 14) { t.active(true); t.type = 420; t.frameX = 0; t.frameY = (short)(18 * Dice.Next(6)); int up = Dice.Next(1, 5); for (int k = 1; k <= up && y - k >= top; k++) { Tile l = At(x, y - k); l.active(true); l.type = 419; l.frameX = (short)(18 * (Dice.Next(6) == 0 && k == 1 ? 2 : Dice.Next(2))); l.frameY = 0; } }
					else if (d < 20) { t.active(true); t.type = 424; t.frameX = (short)(18 * Dice.Next(3)); }
					else if (d < 25) { t.active(true); t.type = 445; t.frameX = 0; }
					else if (d < 40 && !t.active()) { t.active(true); t.type = 1; t.frameX = t.frameY = 0; t.actuator(Dice.Next(2) == 0); }
				}
			WorldGen.RangeFrame(left, top, left + 50, top + 40);
			for (int k = 0; k < 40; k++) calls.Add(new[] { left + Dice.Next(50), top + Dice.Next(40) });
		}
		return calls;
	}

	/// Logic sensors of every kind on wires with torches; water, honey and lava under the liquid ones, the player in front of the others.
	private static int[] Sensors(int top)
	{
		Clear(Left - 5, top - 5, 120, 20, 0);
		for (int k = 0; k < 28; k++)
		{
			int x = Left + k * 4, y = top + 6; Tile t = At(x, y);
			t.active(true); t.type = 423; t.frameY = (short)(18 * (k % 7)); t.frameX = 0;
			t.wire(true); At(x + 1, y).wire(true); At(x + 1, y).active(true); At(x + 1, y).type = 419; At(x + 1, y).frameX = 0;
			if (k % 7 >= 3) { t.liquid = (byte)(k * 9); t.liquidType(k % 3); }
			int id = TELogicSensor.Place(x, y);
			((TELogicSensor)TileEntity.ByID[id]).FigureCheckState();
		}
		Player p = Main.player.First(q => q.active);
		p.position = new Microsoft.Xna.Framework.Vector2((Left + 9) * 16, (top + 4) * 16);
		return new[] { Left, top };
	}

	/// Pumps with liquid, teleporters with somebody on them, timers, levers and switches.
	private static void Pumps(int top, out List<int[]> calls)
	{
		Clear(Left - 5, top - 5, 200, 30, 0);
		calls = new List<int[]>();
		for (int x = Left; x < Left + 190; x++) { Tile t = At(x, top + 8); t.active(true); t.type = 1; }
		for (int k = 0; k < 6; k++)
		{
			int x = Left + k * 16;
			WorldGen.PlaceObject(x + 1, top + 7, 142, mute: true); WorldGen.PlaceObject(x + 9, top + 7, 143, mute: true);
			for (int i = x; i < x + 12; i++) At(i, top + 7).wire(true);
			for (int i = x - 1; i < x + 4; i++) for (int j = top + 5; j < top + 8; j++) { At(i, j).liquid = (byte)(40 * k + 30); At(i, j).liquidType(k % 4); }
			calls.Add(new[] { x + 5, top + 7, 1 });
		}
		for (int k = 0; k < 3; k++)
		{
			int x = Left + 100 + k * 20;
			WorldGen.PlaceObject(x + 1, top + 7, 235, mute: true); WorldGen.PlaceObject(x + 13, top + 7, 235, mute: true);
			for (int i = x; i < x + 15; i++) At(i, top + 7).wire(true);
			NPC n = Main.npc[190 + k]; n.SetDefaults(46); n.active = true; n.whoAmI = 190 + k; n.position = new Microsoft.Xna.Framework.Vector2(x * 16 + 12, (top + 7) * 16 - n.height);
			calls.Add(new[] { x + 7, top + 7, 1 });
		}
		int at = Left + 165;
		for (int s = 0; s < 5; s++) { WorldGen.PlaceTile(at + s * 2, top + 7, 144, mute: true, forced: false, -1, s); At(at + s * 2, top + 7).wire(true); calls.Add(new[] { at + s * 2, top + 7 }); }
		WorldGen.PlaceObject(at + 12, top + 7, 132, mute: true); calls.Add(new[] { at + 12, top + 7 });
		WorldGen.PlaceTile(at + 15, top + 7, 136, mute: true); calls.Add(new[] { at + 15, top + 7 });
	}
}
