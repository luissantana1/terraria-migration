using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.ID;
using M = Terraria.Main;

namespace Microsoft.Xna.Framework
{
	public struct Vector2
	{
		public float X, Y;
		public Vector2(float x, float y) { X = x; Y = y; }
		public static Vector2 operator *(Vector2 v, float f) => new Vector2(v.X * f, v.Y * f);
	}
	public struct Color
	{
		public string Desc;
		public Color(int r, int g, int b) { Desc = "I" + r + "," + g + "," + b; }
		public Color(int r, int g, int b, int a) { Desc = "I" + r + "," + g + "," + b + "," + a; }
		public Color(float r, float g, float b) { Desc = "F" + r.ToString("R") + "," + g.ToString("R") + "," + b.ToString("R"); }
	}
	public static class MathHelper
	{
		public static float Clamp(float value, float min, float max) { value = ((value > max) ? max : value); value = ((value < min) ? min : value); return value; }
	}
}

namespace Terraria.ID
{
	public static class TorchID
	{
		public static readonly short Count = 24;
#include_torch
	}
}

namespace Terraria.PortDiag
{
	internal static class PortDiagEnv { public static readonly bool RustLive = true; }
}

namespace Terraria
{
	public class Tile
	{
		public ushort type; public short frameX, frameY; public byte liquid; public bool act;
		public bool active() => act;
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
	public class Dust
	{
		public Vector2 velocity; public float fadeIn, scale; public bool noGravity, noLight, noLightEmittance;
		public static List<string> Calls = new List<string>();
		static int counter;
		public static void Reset() { counter = 0; Calls.Clear(); }
		public static int NewDust(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)
		{
			int idx = ++counter;
			Calls.Add("NewDust(" + Position.X + "," + Position.Y + "," + Width + "," + Height + "," + Type + "," + SpeedX + "," + SpeedY + "," + Alpha + "," + (newColor.Desc ?? "default") + "," + Scale + ")");
			Main.dust[idx] = new Dust { velocity = new Vector2(0.5f, 0.25f), scale = Scale };
			return idx;
		}
		public string State() => "[v=" + velocity.X + "," + velocity.Y + " s=" + scale + " f=" + fadeIn + " g=" + noGravity + " l=" + noLight + " e=" + noLightEmittance + "]";
	}
	public static class Main
	{
		public static int DiscoR = 17, DiscoG = 34, DiscoB = 51;
		public static int maxTilesX = 4200;
		public static Tile[,] tile = new Tile[4300, 1300];
		public static bool[] tileSolid = new bool[800];
		public static bool[] tileStone = new bool[800], tileMoss = new bool[800], tileAlch = new bool[800];
		public static Dust[] dust = new Dust[6001];
		public static UnifiedRandom rand;
		static Main()
		{
#include_tables
			for (int t = 0; t < 800; t++) tileSolid[t] = t % 5 != 4;
			dust[6000] = new Dust();
		}
	}
	public static partial class WorldGen
	{
		public static readonly int beachDistance = 380;
		public static UnifiedRandom genRand => Main.rand;
		public static bool solidAbove;
		public static bool SolidTile(int i, int j) => solidAbove ^ (((i * 31 + j) & 1) == 1 && false);
#include_method
	}
}

public static unsafe class Program
{
	static string Describe(int ret, string draws)
	{
		var sb = new StringBuilder();
		sb.Append("ret=").Append(ret).Append(" ").Append(string.Join(";", Dust.Calls)).Append(" ");
		if (ret != 6000 && ret > 0) sb.Append(M.dust[ret].State());
		sb.Append(" draws=").Append(draws);
		return sb.ToString();
	}

	static void SetTile(int x, int y, int type, bool active) { var t = new Tile { type = (ushort)type, act = active }; M.tile[x, y] = t; }

	static long cases, bad, threw;
	static void FillBase() { foreach (int i in new[] { 1000, 100 }) for (int y = 0; y < 400; y++) M.tile[i, y] = new Tile(); }
	static void Check(int i, int j, int ty, int fx, int fy, int liq, int mode, ulong seed, string cfg)
	{
		cases++;
		var tc = new Tile { type = (ushort)ty, frameX = (short)fx, frameY = (short)fy, liquid = (byte)liq, act = true };
		Dust.Reset();
		M.rand = new UnifiedRandom(mode, seed);
		int r1;
		try { r1 = Terraria.WorldGen.KillTile_MakeTileDust(i, j, tc); }
		catch (NullReferenceException) { threw++; return; }
		string a = Describe(r1, string.Join(";", M.rand.Draws));
		Dust.Reset();
		M.rand = new UnifiedRandom(mode, seed);
		int r2;
		if (!Terraria.PortDiag.TileDustBridge.TryNative(i, j, tc, out r2)) { a += " NATIVE-FALLBACK"; }
		string b = Describe(r2, string.Join(";", M.rand.Draws));
		if (a != b)
		{
			bad++;
			if (bad <= 30) Console.WriteLine("MISMATCH ty=" + ty + " fx=" + fx + " fy=" + fy + " liq=" + liq + " i=" + i + " j=" + j + " mode=" + mode + " seed=" + seed + " " + cfg + "\n  vanilla: " + a + "\n  native : " + b);
		}
	}


	public static int Main(string[] args)
	{
		if (!Terraria.PortDiag.TileDustBridge.Live) { Console.WriteLine("bridge not live"); return 2; }
		FillBase();
		var fxs = new SortedSet<int>(); var fys = new SortedSet<int>();
		for (int v = 0; v <= 2700; v += 18) { fxs.Add(v); fys.Add(v); }
		for (int v = 0; v <= 1500; v += 22) { fxs.Add(v); fys.Add(v); }
		for (int v = 0; v <= 2700; v += 54) { fxs.Add(v); fys.Add(v); }
		foreach (var t in new[] { 34, 36, 66, 72, 90, 108, 144, 180, 216, 252, 288, 324, 360, 396, 432, 468, 504, 540, 576, 612, 846, 954, 1062, 1170, 1332, 1386, 1548, 1654, 2520, 306, 738, 970, 1132, 1348, 1564, 1890, 2196, 270, 486, 45, 110, 132, 176, 198, 1006, 1114, 1222, 1330, 358, 466, 574, 790, 898, 234, 358, 252 })
		{ foreach (int d in new[] { -1, 0, 1 }) { fxs.Add(t + d); fys.Add(t + d); } }
		fxs.Add(-18); fys.Add(-22); fys.Add(-1);
		var fxl = new List<int>(fxs); var fyl = new List<int>(fys);
		int[] fxSmall = { 0, 18, 36, 90, 324, 1548, 2000 }; int[] fySmall = { 0, 18, 36, 72, 198, 1000 };
		Console.WriteLine("fx values " + fxl.Count + ", fy values " + fyl.Count);
		int[] modes = { 0, 1, 2, 3, 4 };
		// Plain sweeps: no tile map, i = 1000.
		for (int ty = 0; ty < 800; ty++)
		{
			foreach (int mode in modes)
			{
				ulong seed = (ulong)(ty * 7 + mode);
				foreach (int fx in fxl) foreach (int fy in fySmall) Check(1000, 200, ty, fx, fy, 0, mode, seed, "sweepX");
				foreach (int fy in fyl) foreach (int fx in fxSmall) Check(1000, 200, ty, fx, fy, 0, mode, seed, "sweepY");
			}
		}
		Console.WriteLine("plain sweeps done: cases " + cases + " bad " + bad);
		// Liquid and SolidTile variants (518), and the sparse cross product.
		for (int ty = 0; ty < 800; ty++)
			foreach (int liq in new[] { 0, 17, 48, 100, 255 })
				foreach (bool sa in new[] { false, true })
				{
					Terraria.WorldGen.solidAbove = sa;
					Check(1000, 200, ty, 0, 0, liq, 2, (ulong)liq, "liq");
					Check(1000, 200, ty, 0, 18, liq, 2, (ulong)liq, "liq");
				}
		Terraria.WorldGen.solidAbove = false;
		var fxc0 = new List<int>(); var fyc0 = new List<int>();
		for (int k = 0; k < fxl.Count; k += 3) fxc0.Add(fxl[k]);
		for (int k = 0; k < fyl.Count; k += 3) fyc0.Add(fyl[k]);
		// Tile maps for the tree trunk, palm trunk and the blocks reading the tile below.
		int[] grounds = { 23, 661, 60, 70, 109, 199, 662, 147, 2, 234, 116, 112, 0, 4, 9 };
		foreach (int ty in new[] { 5, 323, 529, 530, 705, 137 })
			foreach (int i in new[] { 1000, 100, 3, 4199 })
				foreach (int g in grounds)
					foreach (int d in new[] { 0, 1, 3, 6 })
						foreach (int c in new[] { -1, 0, 1 })
							foreach (bool nullBelow in new[] { false, true })
							{
								int j = 200;
								// clear
								for (int x = i - 2; x <= i + 2; x++) for (int y = j - 6; y <= j + 10; y++) if (x >= 0 && x < 4300) M.tile[x, y] = null;
								for (int x = i - 1; x <= i + 1; x++)
								{
									if (x < 0) continue;
									int cc = x - i;
									if (cc != c && cc != 0 && c != 0) continue;
									for (int y = j; y < j + d; y++) SetTile(x, y, y % 2 == 0 ? 0 : g, false);
									SetTile(x, j + d, g, true);
									if (!nullBelow) SetTile(x, j + d + 1, 2, true);
									SetTile(x, j - 1, g, true); SetTile(x, j - 2, g, true); SetTile(x, j - 3, g, true);
								}
								foreach (int fx in fxc0)
									foreach (int fy in fySmall)
									{
										Check(i, j, ty, fx, fy, 0, 2, (ulong)(g + d), "map g=" + g + " d=" + d + " c=" + c + " nb=" + nullBelow);
									}
								foreach (int fy in fyc0)
									foreach (int fx in fxSmall)
										Check(i, j, ty, fx, fy, 0, 2, (ulong)(g + d), "map g=" + g + " d=" + d + " c=" + c + " nb=" + nullBelow);
							}
		FillBase();
		Console.WriteLine("vanilla threw (null tile read) " + threw);
		Console.WriteLine("maps done: cases " + cases + " bad " + bad);
		// The sparse cross product on every type.
		var fxc = new List<int>(); var fyc = new List<int>();
		for (int k = 0; k < fxl.Count; k += 4) fxc.Add(fxl[k]);
		for (int k = 0; k < fyl.Count; k += 4) fyc.Add(fyl[k]);
		for (int ty = 0; ty < 800; ty++)
			foreach (int fx in fxc) foreach (int fy in fyc) Check(1000, 200, ty, fx, fy, 0, 2 + (fx + fy) % 3, (ulong)(fx * 3 + fy), "cross");
		Console.WriteLine("DONE cases " + cases + " mismatches " + bad);
		return bad == 0 ? 0 : 1;
	}
}
