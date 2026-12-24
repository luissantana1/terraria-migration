// Plan 75, 15b-4: the living world. Vanilla mines, places, converts, grows and updates a loaded world; `trs_game`'s game_life_check repeats it.
//   STATE_SCENE=living with STATE_DUMP_TICKS=load (tools/life-calls.sh). No client: one character stands at the spawn point.
// A line of DIR/calls.txt: kind, five numbers, then a hash of `Main.rand` and of the tiles around (x, y) after the call, `throws` if it threw.
//   K x y fail  KillTile     k x y  KillWall     P x y type style  PlaceTile     O x y type style  PlaceObject     w x y wall  PlaceWall
//   C x y conversion size  Convert     R x y type style  ReplaceTile     r x y wall  ReplaceWall     S x y slope  SlopeTile     B x y  PoundTile
//   L x y liquid amount  PlaceLiquid     T x y underground  AttemptToGrowTreeFromSapling     U n  n times UpdateWorld     M  dropMeteor
//   H  the hard mode change     V what value  a value of Main (day, rain, rate, hard mode)     W  the state is written
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;

namespace Terraria.PortDiag;

internal static class StateLife
{
	private static readonly Random Dice = new Random(int.Parse(Environment.GetEnvironmentVariable("STATE_SEED") ?? "12345"));
	private static Action _write;
	/// STATE_STOP=N: the state is written before and after call N, and the scene ends: to see what one call does differently.
	private static readonly int Stop = int.Parse(Environment.GetEnvironmentVariable("STATE_STOP") ?? "-1");
	private static string _dir;

	internal static void Play(string dir, Player p, Action write)
	{
		_write = write; _dir = dir; StateScene.Begin(dir);
		Main.gameMenu = false; Main.netMode = 2; Main.myPlayer = 255;
		Main.player[0] = p; p.whoAmI = 0; p.active = true; p.dead = false;
		p.position = new Microsoft.Xna.Framework.Vector2(Main.spawnTileX * 16, Main.spawnTileY * 16 - 48);
		var places = Places();
		write();
		// Every kind of tile and wall there is in this world, some of each.
		foreach (var part in places.Keys.OrderBy(k => k).Select((k, i) => (k, i)).GroupBy(x => x.i * 2 / places.Count, x => x.k))
		{
			foreach (int kind in part)
				foreach (var (x, y) in places[kind])
					if (kind >= 10000) Call('k', x, y);
					else { if (Dice.Next(4) == 0) Call('K', x, y, 1); Call('K', x, y); }
			Written();
		}
		// Building on the surface and in caves.
		for (int n = 0; n < 700; n++)
		{
			var (x, y) = Floor(n % 3 == 0);
			switch (Dice.Next(9))
			{
				case 0: case 1: Call('P', x, y, Dice.Next(ID.TileID.Count)); break;
				// Style 0: a style that is not there makes furniture whose frame checks call each other until vanilla's stack is full.
				case 2: case 3: Call('O', x, y, Dice.Next(ID.TileID.Count)); break;
				case 4: Call('w', x, y, Dice.Next(1, ID.WallID.Count)); Call('r', x, y, Dice.Next(1, ID.WallID.Count)); break;
				case 5: Call('R', x, y + 1, Dice.Next(ID.TileID.Count), 0); break;
				case 6: Call('S', x, y + 1, Dice.Next(5)); Call('B', x, y + 1); break;
				case 7: Call('L', x, y, Dice.Next(4), Dice.Next(1, 256)); break;
				case 8: Call('P', x, y, new[] { 20, 590, 595, 615 }[Dice.Next(4)], Dice.Next(4)); Call('T', x, y, Dice.Next(2)); break;
			}
		}
		Written();
		for (int c = 0; c < 26; c++) if (c != 21) for (int n = 0; n < 6; n++) { var (x, y) = Floor(n % 2 == 0); Call('C', x, y, c, Dice.Next(2, 9)); }
		Written();
		// Time passes: day, night, rain, at the usual speed and at Journey's fastest.
		Call('V', 2, 24);
		for (int n = 0; n < 40; n++) { Call('V', 0, n / 10 & 1); Call('V', 1, n / 5 & 1); Call('U', 25); }
		Written();
		for (int n = 0; n < 3; n++) Call('M');
		Call('H'); Call('V', 3, 1);
		Written();
		for (int n = 0; n < 40; n++) { Call('V', 0, n / 10 & 1); Call('V', 1, n / 5 & 1); Call('U', 25); }
		Written();
		File.WriteAllLines(Path.Combine(dir, "calls.txt"), StateScene.Lines);
		Console.WriteLine("[SCENE] " + places.Count + " kinds of tiles and walls, " + StateScene.Lines.Count + " calls");
	}

	/// Up to five places of every kind of tile (its number) and of wall (10000 and its number).
	private static Dictionary<int, List<(int, int)>> Places()
	{
		var r = new Dictionary<int, List<(int, int)>>(); var seen = new Dictionary<int, int>();
		void Add(int kind, int x, int y)
		{
			if (!r.TryGetValue(kind, out var l)) { r[kind] = l = new List<(int, int)>(); seen[kind] = 0; }
			int n = seen[kind]++;
			if (n < 5) l.Add((x, y)); else if (Dice.Next(n + 1) is int k && k < 5) l[k] = (x, y);
		}
		for (int x = 50; x < Main.maxTilesX - 50; x++)
			for (int y = 50; y < Main.maxTilesY - 50; y++)
			{
				Tile t = Main.tile[x, y];
				if (t.active()) Add(t.type, x, y);
				if (t.wall > 0) Add(10000 + t.wall, x, y);
			}
		return r;
	}

	/// An empty place with ground below it.
	private static (int, int) Floor(bool surface)
	{
		for (int tries = 0; tries < 3000; tries++)
		{
			int x = Dice.Next(60, Main.maxTilesX - 60), y = surface ? 60 : Dice.Next((int)Main.worldSurface, Main.maxTilesY - 60);
			for (int k = 0; k < 900 && y < Main.maxTilesY - 60; k++, y++)
				if (!Main.tile[x, y].active() && WorldGen.SolidTile(x, y + 1)) return (x, y);
		}
		// Skyblock: hardly any ground.
		return (Main.spawnTileX + Dice.Next(-30, 31), Main.spawnTileY - 1);
	}

	private static void Written() { if (Stop >= 0 && StateScene.Lines.Count != Stop && StateScene.Lines.Count != Stop + 2) { StateScene.Lines.Add("N 0 0 0 0 0"); return; } StateScene.Lines.Add("W 0 0 0 0 0"); _write(); File.WriteAllLines(Path.Combine(_dir, "calls.txt"), StateScene.Lines); }

	private static void Call(char kind, int a = 0, int b = 0, int c = 0, int d = 0)
	{
		if (Stop >= 0 && StateScene.Lines.Count == Stop) Written();
		string end = ""; StateScene.Now = $"{kind} {a} {b} {c} {d}";
		try
		{
			switch (kind)
			{
				case 'K': WorldGen.KillTile(a, b, c != 0); break;
				case 'k': WorldGen.KillWall(a, b); break;
				case 'P': WorldGen.PlaceTile(a, b, c, mute: false, forced: false, -1, d); break;
				case 'O': WorldGen.PlaceObject(a, b, c, mute: false, d); break;
				case 'w': WorldGen.PlaceWall(a, b, c); break;
				case 'C': WorldGen.Convert(a, b, c, d); break;
				case 'R': WorldGen.ReplaceTile(a, b, c, d); break;
				case 'r': WorldGen.ReplaceWall(a, b, (ushort)c); break;
				case 'S': WorldGen.SlopeTile(a, b, c); break;
				case 'B': WorldGen.PoundTile(a, b); break;
				case 'L': WorldGen.PlaceLiquid(a, b, (byte)c, (byte)d); break;
				case 'T': WorldGen.AttemptToGrowTreeFromSapling(a, b, c != 0); break;
				case 'U': for (int i = 0; i < a; i++) WorldGen.UpdateWorld(); break;
				case 'M': WorldGen.dropMeteor(); break;
				case 'H': try { typeof(WorldGen).GetMethod("initializeHardMode", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, null); } catch (TargetInvocationException e) { throw e.InnerException; } break;
				case 'V':
					if (a == 0) Main.dayTime = b != 0;
					else if (a == 1) { Main.raining = b != 0; Main.maxRaining = b * 0.8f; }
					else if (a == 2) Main.desiredWorldTilesUpdateRate = b;
					else Main.hardMode = b != 0;
					break;
			}
		}
		catch (Exception e) { end = " throws " + e.GetType().Name; if (Environment.GetEnvironmentVariable("STATE_TRACE") != null) Console.WriteLine($"[SCENE] {kind} {a} {b} {c} {d}: {e}"); }
		StateScene.Lines.Add($"{kind} {a} {b} {c} {d} 0 {StateScene.Random():x} {(a > 12 && b > 12 ? StateScene.Tiles(a, b) : 0):x}{end}");
		if (Stop < 0 || StateScene.Lines.Count < Stop + 2) return;
		Written();
		File.WriteAllLines(Path.Combine(_dir, "calls.txt"), StateScene.Lines);
		Console.Out.Flush();
		Environment.Exit(0);
	}
}
