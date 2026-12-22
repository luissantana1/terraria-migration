// Plan 72, 10b-9h2: differential harness for the native WorldGen.KillWall_MakeWallDust and KillWall_PlaySounds. tools/wall-kill-diff.sh pastes the
// pristine method text into the WorldGen stub below; the real csharp/common/PortDiag/WallKillBridge.cs is compiled in. For every wall type 0-399 and
// many random streams it runs the managed body and the native hook and compares every Main.rand draw, every Dust.NewDust call (with its arguments),
// the dust writes and every sound.
using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.ID;

namespace Microsoft.Xna.Framework
{
	public struct Vector2 { public float X, Y; public Vector2(float x, float y) { X = x; Y = y; } public static Vector2 operator *(Vector2 v, float f) => new Vector2(v.X * f, v.Y * f); }
	public struct Color { public string D; public Color(int r, int g, int b) { D = r + "," + g + "," + b; } public Color(int r, int g, int b, int a) { D = r + "," + g + "," + b + "," + a; } }
}
namespace Terraria.PortDiag { internal static class PortDiagEnv { public static readonly bool RustLive = true; } }
namespace Terraria.Audio
{
	public class LegacySoundStyle { public string N; }
	public static class SoundEngine
	{
		public static void PlaySound(int type, int x = -1, int y = -1, int Style = 1, float volumeScale = 1f, float pitchOffset = 0f) { H.T("sound " + type + " " + x + "," + y + " " + Style); }
		public static void PlaySound(LegacySoundStyle type, int x = -1, int y = -1) { H.T("sound " + type.N + " " + x + "," + y); }
	}
}
namespace Terraria.ID
{
	public static class SoundID { public static readonly LegacySoundStyle NPCHit25 = new LegacySoundStyle { N = "NPCHit25" }; }
	public static class TileID { public static readonly ushort Count = 754; public static class Sets { public static bool[] FramesOnKillWall = new bool[754]; } }
}
namespace Terraria.DataStructures { public interface IEntitySource { } }
namespace Terraria
{
	public static class H { public static List<string> Trace = new List<string>(); public static void T(string s) { Trace.Add(s); } }
	public class UnifiedRandom
	{
		public int Mode; public ulong State;
		public UnifiedRandom(int mode, ulong seed) { Mode = mode; State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		int Pick(int lo, int hi) { int v; if (Mode == 0) v = lo; else if (Mode == 1) v = hi - 1; else { State = State * 6364136223846793005UL + 1442695040888963407UL; v = lo + (int)((State >> 33) % (ulong)(hi - lo)); } H.T("rand " + lo + "," + hi + "=" + v); return v; }
		public int Next(int max) => Pick(0, max);
		public int Next(int min, int max) => Pick(min, max);
	}
	public class Tile
	{
		public ushort wall, type; public bool painted = true;
		public void ClearWallPaintAndCoating() { painted = false; H.T("clearpaint"); }
	}
	public class WallSrc : Terraria.DataStructures.IEntitySource { public int X, Y; }
	public class NPC { public static bool downedBoss3, downedGolemBoss; }
	public class Item
	{
		public static int NewItem(Terraria.DataStructures.IEntitySource source, int X, int Y, int Width, int Height, int Type, int Stack = 1, bool noBroadcast = false, int pfix = 0, bool noGrabDelay = false, bool reverseLookup = false)
		{ var w = (WallSrc)source; H.T("item " + w.X + "," + w.Y + " " + X + "," + Y + " " + Width + "x" + Height + " t" + Type + " " + Stack); return 0; }
	}
	public class Dust
	{
		public Vector2 velocity = new Vector2(1.5f, -2.25f); public bool noGravity;
		static int _n;
		public static void Reset() { _n = 0; for (int i = 0; i < 20; i++) Main.dust[i] = new Dust(); }
		public static int NewDust(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)
		{
			int i = _n++ % 20; Main.rand.Next(3); // a client-like draw inside NewDust
			H.T("dust " + Position.X + "," + Position.Y + " " + Width + "x" + Height + " t" + Type + " " + SpeedX + "," + SpeedY + " a" + Alpha + " c" + (newColor.D ?? "default") + " s" + Scale + " -> " + i);
			Main.dust[i] = new Dust(); return i;
		}
	}
	public static class Main
	{
		public static UnifiedRandom rand; public static Dust[] dust = new Dust[20]; public static int DiscoR = 11, DiscoG = 22, DiscoB = 33;
		public static int maxTilesX = 300, maxTilesY = 300;
		public static Tile[,] tile = new Tile[302, 302];
		public static bool[] wallDungeon = new bool[400];
	}
	public static class WorldGen
	{
		public static UnifiedRandom genRand => Main.rand;
		public static bool Native;
#include_methods
		public static Terraria.DataStructures.IEntitySource GetItemSource_FromWallBreak(int x, int y) => new WallSrc { X = x, Y = y };
		public static void SquareWallFrame(int i, int j, bool resetFrame = true) { H.T("squarewall " + i + "," + j); }
		public static void TileFrame(int i, int j, bool resetFrame = false, bool noBreak = false) { H.T("tileframe " + i + "," + j); }
		public static int RunDrops(Tile t) => KillWall_GetItemDrops(t);
		public static bool RunFail(bool f, Tile t) => KillWall_CheckFailure(f, t);
		public static void RunDropItems(int i, int j, Tile t) => KillWall_DropItems(i, j, t);
		public static void RunDust(int i, int j, Tile t) => KillWall_MakeWallDust(i, j, t);
		public static void RunSound(int i, int j, Tile t) => KillWall_PlaySounds(i, j, t);
	}
	public static class Program
	{
		public static int Main()
		{
			if (!Terraria.PortDiag.WallKillBridge.Live) { Console.WriteLine("bridge not live"); return 2; }
			long cases = 0, bad = 0, draws = 0;
			for (int w = 0; w < 400; w++)
				for (int mode = 0; mode < 3; mode++)
					for (int s = 0; s < (mode == 2 ? 40 : 1); s++)
						for (int m = 0; m < 2; m++)
						{
							string[] r = new string[2];
							for (int nat = 0; nat < 2; nat++)
							{
								WorldGen.Native = nat == 1; Terraria.Main.rand = new UnifiedRandom(mode, (ulong)(w * 977 + s)); Terraria.Dust.Reset(); H.Trace.Clear();
								var t = new Tile { wall = (ushort)w };
								if (m == 0) WorldGen.RunDust(100, 200, t); else WorldGen.RunSound(100, 200, t);
								string d = ""; for (int k = 0; k < 20; k++) d += Terraria.Main.dust[k].velocity.X + "," + Terraria.Main.dust[k].velocity.Y + (Terraria.Main.dust[k].noGravity ? "g" : "") + ";";
								r[nat] = string.Join(" | ", H.Trace) + " || " + d;
							}
							cases++;
							if (r[0].Contains("rand 0,2") || r[0].Contains("rand 68") || r[0].Contains("rand 88")) draws++;
							if (r[0] != r[1] && bad++ < 10) Console.WriteLine("MISMATCH wall " + w + " mode " + mode + " seed " + s + " method " + m + "\n  vanilla " + r[0] + "\n  native  " + r[1]);
						}
			// 9h2b: KillWall at random positions (border and null tiles included), the drop table, CheckFailure, DropItems.
			for (int w = 0; w < 400; w++)
				for (int k = 0; k < 24; k++)
				{
					string[] r = new string[2];
					int i = k == 0 ? -1 : k == 1 ? 300 : k == 2 ? 0 : k == 3 ? 299 : 5 + (w * 7 + k * 13) % 280, j = k == 4 ? 300 : 5 + (w * 3 + k * 11) % 280;
					for (int nat = 0; nat < 2; nat++)
					{
						WorldGen.Native = nat == 1; Terraria.Main.rand = new UnifiedRandom(k % 3, (ulong)(w * 31 + k)); Terraria.Dust.Reset(); H.Trace.Clear();
						for (int t = 0; t < 400; t++) Terraria.Main.wallDungeon[t] = t % 9 == 0 || t == 7 || t == 8 || t == 9;
						for (int t = 0; t < 754; t++) Terraria.ID.TileID.Sets.FramesOnKillWall[t] = t % 5 == 0;
						NPC.downedBoss3 = (k & 1) != 0; NPC.downedGolemBoss = (k & 2) != 0;
						for (int x = 0; x < 302; x++) for (int y = 0; y < 302; y++) Terraria.Main.tile[x, y] = null;
						if (i >= 0 && i < 302 && j >= 0 && j < 302 && k % 7 != 6) Terraria.Main.tile[i, j] = new Tile { wall = (ushort)w, type = (ushort)((w * 11 + k) % 800) };
						string ret = "";
						try
						{
							switch (k % 4)
							{
							case 0: case 1: WorldGen.KillWall(i, j, k % 5 == 0); break;
							case 2: ret = WorldGen.RunDrops(new Tile { wall = (ushort)w }) + " " + WorldGen.RunFail(k % 3 == 0, new Tile { wall = (ushort)w }); break;
							case 3: WorldGen.RunDropItems(i, j, new Tile { wall = (ushort)w }); break;
							}
						}
						catch (Exception e) { while (e.InnerException != null) e = e.InnerException; ret = "threw " + e.GetType().Name; }
						Tile tt = i >= 0 && i < 302 && j >= 0 && j < 302 ? Terraria.Main.tile[i, j] : null;
						r[nat] = ret + " | " + string.Join(" | ", H.Trace) + " || " + (tt == null ? "null" : tt.wall + "/" + tt.painted);
					}
					cases++;
					if (r[0] != r[1] && bad++ < 10) Console.WriteLine("MISMATCH 9h2b wall " + w + " k " + k + "\n  vanilla " + r[0] + "\n  native  " + r[1]);
				}
			Console.WriteLine("native calls dust " + Terraria.PortDiag.WallKillBridge.CallsDust + " sound " + Terraria.PortDiag.WallKillBridge.CallsSound + " kill " + Terraria.PortDiag.WallKillBridge.CallsKill);
			Console.WriteLine("DONE cases " + cases + " with a draw " + draws + " mismatches " + bad);
			return bad == 0 ? 0 : 1;
		}
	}
}
