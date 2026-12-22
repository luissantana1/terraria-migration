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
namespace Terraria.ID { public static class SoundID { public static readonly LegacySoundStyle NPCHit25 = new LegacySoundStyle { N = "NPCHit25" }; } }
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
	public class Tile { public ushort wall; }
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
	}
	public static class WorldGen
	{
		public static UnifiedRandom genRand => Main.rand;
		public static bool Native;
#include_methods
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
			Console.WriteLine("native calls dust " + Terraria.PortDiag.WallKillBridge.CallsDust + " sound " + Terraria.PortDiag.WallKillBridge.CallsSound);
			Console.WriteLine("DONE cases " + cases + " with a draw " + draws + " mismatches " + bad);
			return bad == 0 ? 0 : 1;
		}
	}
}
