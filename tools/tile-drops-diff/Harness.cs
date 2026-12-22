using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.GameContent;
using Terraria.GameContent.Tile_Entities;
using M = Terraria.Main;

namespace Microsoft.Xna.Framework
{
	public struct Vector2
	{
		public float X, Y;
		public Vector2(float x, float y) { X = x; Y = y; }
	}
	public struct Point
	{
		public int X, Y;
		public Point(int x, int y) { X = x; Y = y; }
	}
}

namespace Terraria.DataStructures
{
	public interface IEntitySource { }
	public class EntitySource_TileBreak : IEntitySource { public int X, Y; public EntitySource_TileBreak(int x, int y) { X = x; Y = y; } }
}

namespace Terraria.PortDiag
{
	internal static class PortDiagEnv { public static readonly bool RustLive = true; }
}

namespace Terraria.GameContent
{
	public static class SpecialSeedFeatures { public static bool Extra; public static bool ShouldDropExtraWood => Extra; }
	public static class PressurePlateHelper { public static void DestroyPlate(Point p) { Terraria.Program.Log("DestroyPlate(" + p.X + "," + p.Y + ")"); } }
}
namespace Terraria.GameContent.Tile_Entities
{
	public static class TELogicSensor { public static void Kill(int x, int y) { Terraria.Program.Log("SensorKill(" + x + "," + y + ")"); } }
}

namespace Terraria
{
	public static class Minecart { public static int GetTrackItem(Tile t) { Program.Log("Minecart(" + t.frameX + ")"); return 2000 + t.frameX; } }
	public class Tile
	{
		public ushort type; public short frameX, frameY; public byte liquid; public bool act; public bool hon;
		public bool active() => act;
		public bool honey() => hon;
		public void honey(bool honey) { hon = honey; }
	}
	public class UnifiedRandom
	{
		public int Mode; public ulong State; public List<string> Draws = new List<string>();
		public UnifiedRandom(int mode, ulong seed) { Mode = mode; State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		private int Pick(int lo, int hi)
		{
			int v;
			if (Mode == 0) v = lo;
			else if (Mode == 1) v = hi - 1;
			else { State = State * 6364136223846793005UL + 1442695040888963407UL; v = lo + (int)((State >> 33) % (ulong)(hi - lo)); }
			Draws.Add(lo + "," + hi + "=" + v);
			return v;
		}
		public int Next(int max) => Pick(0, max);
		public int Next(int min, int max) => Pick(min, max);
	}
	public class Player
	{
		public bool cordage, staffOfRegrowthBonus; public int Mask;
		public bool HasItem(int type) { Program.Log("HasItem(" + type + ")"); return ((Mask >> (type == 281 ? 2 : 3)) & 1) != 0; }
	}
	public class NPC
	{
		public Vector2 velocity; public bool netUpdate; public int type;
		static int counter;
		public static void Reset() { counter = 0; }
		public static int NewNPC(Terraria.DataStructures.IEntitySource source, int X, int Y, int Type, int Start = 0, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f, float ai3 = 0f, int Target = 255)
		{
			var s = (Terraria.DataStructures.EntitySource_TileBreak)source;
			int idx = ++counter;
			int r = M.rand.Next(5); // the real NewNPC draws too
			Program.Log("NewNPC(" + s.X + "," + s.Y + "," + X + "," + Y + "," + Type + "," + Start + ")");
			M.npc[idx] = new NPC { type = Type, velocity = new Vector2(0.5f, 0.25f) };
			return idx;
		}
	}
	public static class Main
	{
		public static int netMode; public static bool tenthAnniversaryWorld;
		public static Tile[,] tile = new Tile[4300, 1300];
		public static bool[] tileSolid = new bool[800];
		public static NPC[] npc = new NPC[201];
		public static UnifiedRandom rand;
		static Main() { for (int t = 0; t < 800; t++) tileSolid[t] = t % 5 != 4; }
	}
	public static partial class WorldGen
	{
		public static UnifiedRandom genRand => Main.rand;
		public static int PlayerMask;
		private static Player GetPlayerForTile(int x, int y) { return new Player { Mask = PlayerMask, cordage = (PlayerMask & 1) != 0, staffOfRegrowthBonus = (PlayerMask & 2) != 0 }; }
		private static Terraria.DataStructures.EntitySource_TileBreak GetNPCSource_TileBreak(int x, int y) { return new Terraria.DataStructures.EntitySource_TileBreak(x, y); }
		private static int GetItemDrop_Chests(int x, int y, int type) { Program.Log("Chests(" + x + "," + y + "," + type + ")"); return 1000 + type * 3 + (x & 3); }
		public static int GetItemDrop_Dressers(int style) { Program.Log("Dressers(" + style + ")"); return 3000 + style; }
		private static int GetCampfireItemDrop(int style) { Program.Log("Campfire(" + style + ")"); return 3100 + style; }
		public static int GetItemDrop_Bottles(int style) { Program.Log("Bottles(" + style + ")"); return 3200 + style; }
		public static int GetItemDrop_Platforms(int style) { Program.Log("Platforms(" + style + ")"); return 3300 + style; }
		public static int GetItemDrop_Candles(int style) { Program.Log("Candles(" + style + ")"); return 3400 + style; }
		private static int GetStalactiteEchoDrop(int x, int j, int style) { int r = Main.rand.Next(3); Program.Log("Stalactite(" + x + "," + j + "," + style + ")"); return 4000 + style * 3 + r; }
		public static bool IsHarvestableHerbWithSeed(int type, int style, int y) { Program.Log("Herb(" + type + "," + style + "," + y + ")"); return ((style + y + type) & 1) == 0; }
		public static void dropXmasTree(int x, int y, int obj) { Program.Log("Xmas(" + x + "," + y + "," + obj + ")"); }
		private static void KillTile_GetTreeDrops(int i, int j, Tile tileCache, ref bool dropIsWood, ref bool bonusWood, ref int dropItem, ref int secondaryItem)
		{
			int r = Main.rand.Next(4);
			Program.Log("TreeDrops(" + i + "," + j + "," + dropItem + "," + secondaryItem + ")");
			dropIsWood = (r & 1) != 0; bonusWood = (r & 2) != 0; dropItem = dropItem + 9 + r; if (r == 3) secondaryItem = 27 + secondaryItem;
		}
#include_method
	}
}


namespace Terraria
{
	public static unsafe class Program
	{
		public static List<string> Events = new List<string>();
		public static void Log(string s) { Events.Add(s); }

		static void SetTile(int x, int y, int type, bool active) { M.tile[x, y] = new Tile { type = (ushort)type, act = active }; }
		static long cases, bad;
		static string Run(bool native, int x, int y, int ty, int fx, int fy, bool large, int mode, ulong seed, out string ex)
		{
			ex = null;
			var tc = new Tile { type = (ushort)ty, frameX = (short)fx, frameY = (short)fy, liquid = 7, act = true };
			Events.Clear(); NPC.Reset(); M.npc = new NPC[201];
			M.rand = new UnifiedRandom(mode, seed);
			int di, ds, si, ss; bool np;
			try
			{
				if (native)
				{
					if (!Terraria.PortDiag.TileDropsBridge.TryNative(x, y, tc, large, out di, out ds, out si, out ss, out np)) return "FALLBACK";
				}
				else WorldGen.KillTile_GetItemDrops(x, y, tc, out di, out ds, out si, out ss, out np, large);
			}
			catch (Exception e) { ex = e.GetType().Name; return "THREW " + e.GetType().Name; }
			var sb = new StringBuilder();
			sb.Append(di).Append(',').Append(ds).Append(',').Append(si).Append(',').Append(ss).Append(',').Append(np);
			sb.Append(" tile[hon=").Append(tc.hon).Append(" liq=").Append(tc.liquid).Append("] ").Append(string.Join(";", Events));
			for (int k = 1; k < 5; k++) if (M.npc[k] != null) sb.Append(" npc" + k + "[" + M.npc[k].type + " " + M.npc[k].velocity.X.ToString("R") + "," + M.npc[k].velocity.Y.ToString("R") + " " + M.npc[k].netUpdate + "]");
			sb.Append(" draws=").Append(string.Join(";", M.rand.Draws));
			return sb.ToString();
		}
		static long threw;
		static void Check(int ty, int fx, int fy, bool large, int mode, ulong seed, int cfg, string tag)
		{
			cases++;
			M.netMode = cfg % 3; M.tenthAnniversaryWorld = (cfg & 4) != 0; SpecialSeedFeatures.Extra = (cfg & 8) != 0; WorldGen.PlayerMask = (cfg >> 4) & 15;
			string e1, e2;
			string a = Run(false, 100, 200, ty, fx, fy, large, mode, seed, out e1);
			if (e1 != null) { threw++; if (e1 != "NullReferenceException" && e1 != "IndexOutOfRangeException") { } }
			string b = Run(true, 100, 200, ty, fx, fy, large, mode, seed, out e2);
			if (e1 != null) return; // vanilla itself throws on a hole in a hand-made map
			if (a != b)
			{
				bad++;
				if (bad <= 30) Console.WriteLine("MISMATCH ty=" + ty + " fx=" + fx + " fy=" + fy + " large=" + large + " mode=" + mode + " cfg=" + cfg + " " + tag + "\n  vanilla: " + a + "\n  native : " + b);
			}
		}
		static void FillBase() { for (int y = 0; y < 400; y++) M.tile[100, y] = new Tile(); }

		public static int Main(string[] args)
		{
			if (!Terraria.PortDiag.TileDropsBridge.Live) { Console.WriteLine("bridge not live"); return 2; }
			FillBase();
			var fxs = new SortedSet<int>(); var fys = new SortedSet<int>();
			for (int v = 0; v <= 2700; v += 18) { fxs.Add(v); fys.Add(v); }
			for (int v = 0; v <= 1500; v += 22) { fxs.Add(v); fys.Add(v); }
			for (int v = 0; v <= 1500; v += 34) { fxs.Add(v); }
			for (int v = 0; v <= 2700; v += 54) { fxs.Add(v); fys.Add(v); }
			foreach (var t in new[] { 10, 22, 90, 108, 126, 132, 144, 162, 198, 270, 324, 88, 162 }) foreach (int d in new[] { -1, 0, 1 }) { fxs.Add(t + d); fys.Add(t + d); }
			fxs.Add(-18); fys.Add(-22);
			var fxl = new List<int>(fxs); var fyl = new List<int>(fys);
			int[] fxSmall = { 0, 18, 36, 54, 108, 144, 270, 324 }; int[] fySmall = { 0, 18, 36, 54, 90, 198 };
			int[] modes = { 0, 1, 2, 3, 4 };
			for (int ty = 0; ty < 800; ty++)
				foreach (bool large in new[] { false, true })
					foreach (int mode in modes)
					{
						ulong seed = (ulong)(ty * 7 + mode);
						foreach (int fx in fxl) foreach (int fy in fySmall) Check(ty, fx, fy, large, mode, seed, (fx + fy + mode) % 192, "sweepX");
						foreach (int fy in fyl) foreach (int fx in fxSmall) Check(ty, fx, fy, large, mode, seed, (fx + fy + mode) % 192, "sweepY");
					}
			Console.WriteLine("sweeps done: cases " + cases + " bad " + bad + " vanilla-threw " + threw);
			// Every world/player configuration on the types that read them.
			foreach (int ty in new[] { 5, 596, 616, 634, 323, 225, 83, 84, 3, 73, 52, 62, 382, 61, 74, 71, 72, 589, 584, 583, 586, 585, 587, 588, 171, 428, 423, 13, 19, 33, 693, 21, 467, 88, 215, 314, 637, 519, 528, 571 })
				foreach (int cfg in System.Linq.Enumerable.Range(0, 192))
					foreach (int mode in modes)
						foreach (int fx in fxSmall) foreach (int fy in fySmall) foreach (bool large in new[] { false, true })
							Check(ty, fx, fy, large, mode, (ulong)(cfg * 13 + mode), cfg, "cfg");
			Console.WriteLine("configs done: cases " + cases + " bad " + bad);
			// The palm trunk's ground walk.
			foreach (int g in new[] { 234, 116, 112, 2, 0, 23, 9 })
				foreach (int d in new[] { 0, 1, 3, 7 })
					foreach (bool holes in new[] { false, true })
					{
						for (int yy = 195; yy < 215; yy++) M.tile[100, yy] = null;
						for (int yy = 200; yy < 200 + d; yy++) if (!(holes && yy == 200 + d - 1)) SetTile(100, yy, 0, false);
						SetTile(100, 200 + d, g, true);
						foreach (int cfg in new[] { 0, 4, 8, 12 })
							foreach (int fx in new[] { 0, 88, 100, 132, 133 })
								foreach (int mode in modes) Check(323, fx, 0, false, mode, (ulong)(g + d), cfg, "palm g=" + g + " d=" + d + " h=" + holes);
					}
			Console.WriteLine("DONE cases " + cases + " mismatches " + bad + " (vanilla threw on holes: " + threw + ")");
			return bad == 0 ? 0 : 1;
		}
	}
}
