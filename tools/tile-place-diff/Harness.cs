using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.Enums;
using Terraria.ID;
using Terraria.ObjectData;
using M = Terraria.Main;

namespace Microsoft.Xna.Framework
{
	public struct Vector2 { public float X, Y; public Vector2(float x, float y) { X = x; Y = y; } }
	public struct Point { public int X, Y; public Point(int x, int y) { X = x; Y = y; } }
}
namespace Terraria.DataStructures
{
	[Flags] public enum TileDataType { Tile = 1, TilePaint = 2, Liquid = 4, Slope = 8, Wiring = 16, Actuator = 32, Wall = 64, WallPaint = 128 }
}
namespace Terraria.Enums { public enum LiquidPlacement { Allowed, NotAllowed, OnlyInFullLiquid, OnlyInLiquid } }
namespace Terraria.ObjectData
{
	public class TileObjectData
	{
		public LiquidPlacement WaterPlacement;
		public static TileObjectData GetTileData(int type, int style)
		{
			Terraria.Program.Log("GetTileData(" + type + "," + style + ")");
			if ((type + style) % 5 == 0) return null;
			return new TileObjectData { WaterPlacement = (LiquidPlacement)((type * 3 + style) % 4) };
		}
	}
}
namespace Terraria.Audio
{
	public class LegacySoundStyle { public string Name; public LegacySoundStyle(string n) { Name = n; } }
	public static class SoundEngine
	{
		public static object PlaySound(LegacySoundStyle type, int x = -1, int y = -1, float pitchOffset = 0f, float volumeScale = 1f) { Terraria.Program.Log("Sound(" + type.Name + "," + x + "," + y + ")"); return null; }
		public static object PlaySound(int type, int x = -1, int y = -1, int Style = 1, float volumeScale = 1f, float pitchOffset = 0f) { Terraria.Program.Log("Sound(" + type + "," + x + "," + y + "," + Style + ")"); return null; }
	}
}
namespace Terraria.ID
{
	public static class SoundID
	{
		public static readonly LegacySoundStyle Item27 = new LegacySoundStyle("Item27"), Item30 = new LegacySoundStyle("Item30"), Item48 = new LegacySoundStyle("Item48"), Item49 = new LegacySoundStyle("Item49"),
			Item50 = new LegacySoundStyle("Item50"), Item52 = new LegacySoundStyle("Item52"), Item127 = new LegacySoundStyle("Item127"), Item173 = new LegacySoundStyle("Item173"), Item177 = new LegacySoundStyle("Item177"), NPCHit25 = new LegacySoundStyle("NPCHit25");
	}
	public static class TileID
	{
		public static readonly ushort Count = 754;
		public static class Sets
		{
			public static bool[] IsADripTile = Mk(5, 7, 4), Torches = Mk(4, 13, 93), ResetsHalfBrickPlacementAttempt = Mk(3, 5, 8), BreakableWhenPlacing = Mk(2, 6, 9), NotReallySolid = Mk(7, 9, 5), IsBeam = Mk(11, 7, 3), Platforms = Mk(19, 3, 5),
				tileMossBrick = Mk(13, 5, 7), BasicChest = Mk(21, 6, 11), TruncatesWalls = Mk(17, 4, 6), IsATreeTrunk = Mk(5, 3, 9), PreventsTileReplaceIfOnTopOfIt = Mk(7, 2, 8);
			static bool[] Mk(int a, int b, int c) { var r = new bool[800]; for (int i = 0; i < 800; i++) r[i] = (i * a + b) % (c + 7) < 2 || i == a || i == a * 3; return r; }
		}
	}
	public static class WallID
	{
		public static readonly ushort Count = 367;
		public static class Sets { public static bool[] AllowsPlantsToGrow = Mk(); static bool[] Mk() { var r = new bool[400]; for (int i = 0; i < 400; i++) r[i] = i % 3 != 1; return r; } }
	}
}
namespace Terraria.GameContent { public static class SpecialSeedFeatures { public static bool RainbowSandAndBlackSandWalls; } }
namespace Terraria.PortDiag { internal static class PortDiagEnv { public static readonly bool RustLive = true; } }

namespace Terraria
{
	public class Player { public int direction = 1; }
	public static class Collision { public static bool EmptyTile(int i, int j, bool ignoreTiles = false) { return ((i * 5 + j * 3) & 3) == 0; } }
	public static class Minecart { public static void PlaceTrack(Tile t, int style) { Program.Log("PlaceTrack(" + t.type + "," + style + ")"); } }
	public static class Dust { public static int NewDust(Vector2 p, int w, int h, int type, float sx = 0f, float sy = 0f, int alpha = 0, object c = null, float scale = 1f) { Program.Log("NewDust(" + p.X + "," + p.Y + "," + type + ")"); return 1; } }
	public class Tile
	{
		public ushort type, wall; public short frameX, frameY; public byte liquid, slp, col; public bool act, half, checking;
		public bool active() => act;
		public void active(bool active) { act = active; }
		public bool nactive() => act;
		public bool halfBrick() => half;
		public void halfBrick(bool halfBrick) { half = halfBrick; }
		public byte slope() => slp;
		public void slope(byte s) { slp = s; }
		public bool bottomSlope() => slp == 3 || slp == 4;
		public bool topSlope() => slp == 1 || slp == 2;
		public int blockType() { if (half) return 1; int n = slp; if (n > 0) n++; return n; }
		public bool checkingLiquid() => checking;
		public void color(byte c) { col = c; }
		public void Clear(TileDataType t)
		{
			if ((t & TileDataType.Tile) != 0) { type = 0; act = false; frameX = 0; frameY = 0; }
			if ((t & TileDataType.TilePaint) != 0) col = 0;
			if ((t & TileDataType.Slope) != 0) { slp = 0; half = false; }
		}
		public string Dump() => type + "/" + wall + "/" + frameX + "/" + frameY + "/" + liquid + "/" + slp + "/" + col + "/" + act + "/" + half + "/" + checking;
	}
	public class UnifiedRandom
	{
		public int Mode; public ulong State; public List<string> Draws = new List<string>();
		public UnifiedRandom(int mode, ulong seed) { Mode = mode; State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		private int Pick(int lo, int hi)
		{
			int v;
			if (Mode == 0) v = lo; else if (Mode == 1) v = hi - 1;
			else { State = State * 6364136223846793005UL + 1442695040888963407UL; v = lo + (int)((State >> 33) % (ulong)(hi - lo)); }
			Draws.Add(lo + "," + hi + "=" + v);
			return v;
		}
		public int Next(int max) => Pick(0, max);
		public int Next(int min, int max) => Pick(min, max);
	}
	public static class RandExt { public static T NextFromList<T>(this UnifiedRandom random, params T[] objs) { return objs[random.Next(objs.Length)]; } }
	public static class Main
	{
		public static int maxTilesX = 4200, maxTilesY = 1200;
		public static double rockLayer = 700, worldSurface = 500;
		public static bool remixWorld, notTheBeesWorld, dontStarveWorld, tenthAnniversaryWorld;
		public static Tile[,] tile = new Tile[4300, 1300];
		public static bool[] tileNoAttach = new bool[800], tileTable = new bool[800], tileSolid = new bool[800], tileCut = new bool[800], tileFrameImportant = new bool[800], tileSolidTop = new bool[800], tileMoss = new bool[800], tileAlch = new bool[800];
		public static Player[] player = { new Player { direction = 1 }, new Player { direction = -1 } };
		public static UnifiedRandom rand;
		static Main()
		{
			for (int t = 0; t < 800; t++) { tileSolid[t] = t % 5 != 4; tileCut[t] = t % 7 == 3; tileFrameImportant[t] = t % 4 == 1; tileSolidTop[t] = t % 11 == 2; }
			foreach (int t in new[] { 179, 381, 534, 536, 539, 625, 627, 180, 181, 182, 183 }) tileMoss[t] = true;
			foreach (int t in new[] { 82, 83, 84 }) tileAlch[t] = true;
		}
	}
	public static partial class WorldGen
	{
		public static UnifiedRandom genRand => Main.rand;
		public static volatile bool isGeneratingOrLoadingWorld;
		public static bool remixWorldGen;
#include_helpers
#include_method
	}
}

namespace Terraria
{
	public static unsafe class Program
	{
		public static List<string> Events = new List<string>();
		public static void Log(string s) { Events.Add(s); }
		public static void Touch(int x, int y, int salt)
		{
			if (x < 0 || y < 0 || x >= 4300 || y >= 1300) return;
			if (M.tile[x, y] == null) M.tile[x, y] = new Tile();
			if (((x * 7 + y * 3 + salt) & 3) != 0) { M.tile[x, y].act = true; M.tile[x, y].type = (ushort)((x + salt) % 700); }
		}
		
		static ulong Hash(ulong a) { a ^= a >> 33; a *= 0xff51afd7ed558ccdUL; a ^= a >> 33; a *= 0xc4ceb9fe1a85ec53UL; a ^= a >> 33; return a; }
		static int[] interesting = { 0, 1, 2, 3, 4, 5, 20, 23, 24, 27, 38, 53, 57, 59, 60, 61, 70, 71, 78, 109, 110, 116, 112, 147, 199, 201, 226, 234, 380, 579, 5, 10, 19, 10, 59, 57, 1, 38, 137, 190 };
		static void BuildMap(int ci, int Y0, ulong seed)
		{
			for (int x = ci - 4; x <= ci + 4; x++) for (int y = Y0 - 5; y <= Y0 + 5; y++) { if (x >= 0 && x < 4300) M.tile[x, y] = null; }
			for (int x = ci - 3; x <= ci + 3; x++)
				for (int y = Y0 - 4; y <= Y0 + 4; y++)
				{
					if (x < 0 || x >= 4300) continue;
					ulong h = Hash(seed * 1000003UL + (ulong)(x * 131 + y * 7919 + 17));
					if (h % 17 == 0) continue; // a null cell
					var t = new Tile();
					t.act = (h >> 8) % 3 != 0;
					t.type = (ushort)((h >> 16) % 5 == 0 ? (int)((h >> 24) % 760) : interesting[(int)((h >> 24) % (ulong)interesting.Length)]);
					t.wall = (ushort)((h >> 32) % 4 == 0 ? (int)((h >> 36) % 100) : 0);
					t.liquid = (byte)((h >> 44) % 6 == 0 ? 100 : 0);
					t.slp = (byte)((h >> 48) % 7 == 0 ? (int)((h >> 52) % 5) : 0);
					t.half = (h >> 56) % 9 == 0;
					t.checking = (h >> 58) % 13 == 0;
					t.frameX = (short)((h >> 20) % 3 * 18); t.frameY = (short)((h >> 22) % 3 * 18);
					M.tile[x, y] = t;
				}
		}
		static string Snap(int ci, int Y0)
		{
			var sb = new StringBuilder();
			for (int x = ci - 4; x <= ci + 4; x++) for (int y = Y0 - 5; y <= Y0 + 5; y++) { if (x < 0 || x >= 4300) continue; var t = M.tile[x, y]; sb.Append(t == null ? "-" : t.Dump()).Append('|'); }
			return sb.ToString();
		}
		static long cases, bad, threw;
		static string RunPlace(bool native, int i, int j, int ty, bool mute, bool forced, int plr, int style, int mode, ulong seed, int mapSeed, out bool vthrew)
		{
			vthrew = false;
			int ci = Math.Max(0, Math.Min(4290, i)); int cj = Math.Max(5, Math.Min(1290, j));
			BuildMap(ci, cj, (ulong)mapSeed);
			Events.Clear(); M.rand = new UnifiedRandom(mode, seed);
			bool r;
			try
			{
				if (native) { if (!Terraria.PortDiag.TilePlaceBridge.TryPlaceTile(i, j, ty, mute, forced, plr, style, out r)) return "FALLBACK"; }
				else r = WorldGen.PlaceTile(i, j, ty, mute, forced, plr, style);
			}
			catch (Exception e) { vthrew = true; return "THREW " + e.GetType().Name; }
			return r + " " + string.Join(";", Events) + " " + Snap(ci, cj) + " draws=" + string.Join(";", M.rand.Draws);
		}
		static string RunSounds(bool native, int i, int j, bool fail, int ty, int fx, int mode, ulong seed, out bool vthrew)
		{
			vthrew = false;
			Events.Clear(); M.rand = new UnifiedRandom(mode, seed);
			var t = new Tile { type = (ushort)ty, frameX = (short)fx, act = true };
			try
			{
				if (native) { if (!Terraria.PortDiag.TilePlaceBridge.TryPlaySounds(i, j, fail, t)) return "FALLBACK"; }
				else WorldGen.KillTile_PlaySounds(i, j, fail, t);
			}
			catch (Exception e) { vthrew = true; return "THREW " + e.GetType().Name; }
			return string.Join(";", Events) + " draws=" + string.Join(";", M.rand.Draws);
		}
		static void Report(string what, string a, string b)
		{
			bad++;
			if (bad <= 25) Console.WriteLine("MISMATCH " + what + "\n  vanilla: " + (a.Length > 900 ? a.Substring(0, 900) : a) + "\n  native : " + (b.Length > 900 ? b.Substring(0, 900) : b));
		}
		static void CheckPlace(int i, int j, int ty, bool mute, bool forced, int plr, int style, int mode, ulong seed, int mapSeed, int flags)
		{
			cases++;
			M.remixWorld = (flags & 1) != 0; M.tenthAnniversaryWorld = (flags & 2) != 0; M.notTheBeesWorld = (flags & 4) != 0; WorldGen.remixWorldGen = (flags & 8) != 0;
			Terraria.GameContent.SpecialSeedFeatures.RainbowSandAndBlackSandWalls = (flags & 16) != 0; M.dontStarveWorld = (flags & 32) != 0;
			string a = RunPlace(false, i, j, ty, mute, forced, plr, style, mode, seed, mapSeed, out bool vt);
			string b = RunPlace(true, i, j, ty, mute, forced, plr, style, mode, seed, mapSeed, out bool nt);
			if (vt) { threw++; return; }
			if (a != b) Report("PlaceTile i=" + i + " j=" + j + " ty=" + ty + " mute=" + mute + " forced=" + forced + " plr=" + plr + " style=" + style + " mode=" + mode + " map=" + mapSeed + " flags=" + flags, a, b);
		}
		static void CheckSounds(int ty, int fx, bool fail, int mode, bool gen)
		{
			cases++;
			WorldGen.isGeneratingOrLoadingWorld = gen;
			ulong seed = (ulong)(ty * 3 + mode);
			string a = RunSounds(false, 500, 600, fail, ty, fx, mode, seed, out bool vt);
			string b = RunSounds(true, 500, 600, fail, ty, fx, mode, seed, out bool nt);
			WorldGen.isGeneratingOrLoadingWorld = false;
			if (vt) { threw++; return; }
			if (a != b) Report("PlaySounds ty=" + ty + " fx=" + fx + " fail=" + fail + " mode=" + mode + " gen=" + gen, a, b);
		}
		public static int Main(string[] args)
		{
			if (!Terraria.PortDiag.TilePlaceBridge.Live) { Console.WriteLine("bridge not live"); return 2; }
			int[] modes = { 0, 1, 2, 3, 4 };
			foreach (bool fail in new[] { false, true })
				foreach (bool gen in new[] { false, true })
					for (int ty = 0; ty < 800; ty++)
						foreach (int fx in new[] { 0, 18, 54, 100, 269, 270, 300, 540 })
							foreach (int mode in modes) CheckSounds(ty, fx, fail, mode, gen);
			Console.WriteLine("sounds done: cases " + cases + " bad " + bad);
			int[] styles = { 0, 1, 2, 3, 5, 8, 11, 17, -1 };
			for (int ty = 0; ty < 800; ty++)
				foreach (int style in styles)
					foreach (int mode in modes)
						foreach (int map in new[] { 1, 2, 3, 4 })
						{
							int flags = (ty + style + mode + map) % 64;
							CheckPlace(500, 600, ty, (map & 1) == 0, (map & 2) == 0 && mode != 3, mode == 2 ? 0 : -1, style, mode, (ulong)(ty * 31 + style + mode), map, flags);
						}
			Console.WriteLine("placing done: cases " + cases + " bad " + bad + " vanilla-threw " + threw);
			// Every flag combination on the types that read the world flags; border positions.
			foreach (int ty in new[] { 53, 396, 397, 71, 61, 3, 24, 110, 201, 637, 624, 700, 656, 701, 23, 199, 2, 109, 60, 661, 662, 70, 633, 81, 4, 20 })
				foreach (int flags in System.Linq.Enumerable.Range(0, 64))
					foreach (int mode in modes)
						foreach (int map in new[] { 1, 2, 3, 4, 5, 6 }) CheckPlace(500, 600, ty, false, true, -1, 0, mode, (ulong)(flags * 7 + mode), map, flags);
			foreach (var pos in new[] { (-1, 600), (500, -1), (4200, 600), (500, 1200), (0, 0), (6, 1199), (4199, 1199), (500, 1) })
				for (int ty = 0; ty < 760; ty += 1)
					CheckPlace(pos.Item1, pos.Item2, ty, true, true, -1, 0, 2, (ulong)ty, 7, 0);
			Console.WriteLine("DONE cases " + cases + " mismatches " + bad + " (vanilla threw: " + threw + ")");
			return bad == 0 ? 0 : 1;
		}
	}
}
