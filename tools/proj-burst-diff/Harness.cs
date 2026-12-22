// Plan 72, 10b-9f part 2: differential harness for the native Projectile.AI_147_Explosion, CreateGroundExplosion and DoRainbowCrystalStaffExplosion.
// tools/proj-burst-diff.sh pastes the pristine text into the stubs below (the three methods with the rewriter's hooks guarded by H.Native,
// GetCeleb2Color, the Utils helpers, Main.hslToRgb/hue2rgb, Dust.NewDustPerfect/CloneDust, Gore.NewGoreDirect, Framing.GetTileSafely,
// WorldGen.InWorld), compiles it with the real csharp/common/PortDiag/ProjBurstBridge.cs against the game's Mono BCL and FNA.dll, and runs it on
// the game's own Mono runtime, so the vector and color math and the float conversions are the game's. Each case runs the managed bodies and the
// native ones from the same state and compares every Main.rand draw, every dust and gore spawn and the final Main.dust, Main.gore and tile state.
using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;

namespace Terraria.PortDiag
{
	internal static class PortDiagEnv { public static readonly bool RustLive = true; }
}

namespace Terraria
{
	public static class H
	{
		public static bool Native, Client;
		public static List<string> Trace = new List<string>();
		public static void T(string s) { Trace.Add(s); }
		public static string F(float f) { return BitConverter.ToInt32(BitConverter.GetBytes(f), 0).ToString("x"); }
	}

	public class UnifiedRandom
	{
		public ulong State;
		public UnifiedRandom(ulong seed) { State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		private ulong Step() { State = State * 6364136223846793005UL + 1442695040888963407UL; return State >> 11; }
		public int Next(int max) { int v = max <= 0 ? 0 : (int)(Step() % (ulong)max); H.T("rand " + max + "=" + v); return v; }
		public int Next(int min, int max) { int v = max <= min ? min : min + (int)(Step() % (ulong)(max - min)); H.T("rand " + min + "," + max + "=" + v); return v; }
		public double NextDouble() { double d = (Step() & ((1UL << 53) - 1)) / (double)(1UL << 53); H.T("double " + BitConverter.DoubleToInt64Bits(d).ToString("x")); return d; }
	}

	public static class Utils
	{
#include_utils
	}

	public class Tile
	{
		public ushort type; public bool act;
		public bool active() { return act; }
	}

	public static class Framing
	{
#include_framing
	}

	public static class WorldGen
	{
#include_inworld
		public static int KillTile_GetTileDustAmount(bool fail, Tile tileCache) { H.T("dustamount " + tileCache.type); return tileCache.type % 4; }
		public static int KillTile_MakeTileDust(int i, int j, Tile tileCache) { return Dust.NewDust(new Vector2(i * 16, j * 16), 16, 16, tileCache.type % 7); }
	}

	public class Dust
	{
		public Vector2 position, velocity; public float fadeIn, scale, rotation; public bool noGravity, noLight, active; public Color color;
		public int type, alpha, dustIndex; public Rectangle frame; public object shader, customData;
		static int _next;
		public static void Reset() { _next = 0; for (int i = 0; i <= 6000; i++) Main.dust[i] = new Dust { dustIndex = i }; }
		public static int NewDust(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)
		{
			H.T("newdust " + H.F(Position.X) + "," + H.F(Position.Y) + " " + Width + "x" + Height + " t" + Type + " s" + H.F(SpeedX) + "," + H.F(SpeedY) + " a" + Alpha + " c" + newColor.PackedValue.ToString("x") + " sc" + H.F(Scale));
			if (!H.Client || _next >= 5990) return 6000;
			// A client-like spawn: the slot, a random offset and velocity drawn from Main.rand (as vanilla's NewDust does on a client).
			int i = _next++;
			Dust d = Main.dust[i];
			d.active = true; d.type = Type; d.alpha = Alpha; d.color = newColor; d.noGravity = false; d.fadeIn = 0f;
			d.position = new Vector2(Position.X + Main.rand.Next(Width - 4 + 1) + 4f, Position.Y + Main.rand.Next(Height - 4 + 1) + 4f);
			d.velocity = new Vector2((float)Main.rand.Next(-20, 21) * 0.1f + SpeedX, (float)Main.rand.Next(-20, 21) * 0.1f + SpeedY);
			d.scale = 1f + (float)Main.rand.Next(-20, 21) * 0.01f; d.scale *= Scale;
			return i;
		}
#include_dust
	}

	public class Gore
	{
		public Vector2 position, velocity; public float scale; public int type; public bool active;
		static int _next;
		public static void Reset() { _next = 0; for (int i = 0; i <= 600; i++) Main.gore[i] = new Gore(); }
		public static int NewGore(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)
		{
			H.T("newgore " + H.F(Position.X) + "," + H.F(Position.Y) + " v" + H.F(Velocity.X) + "," + H.F(Velocity.Y) + " t" + Type + " sc" + H.F(Scale));
			if (!H.Client || _next >= 590) return 600;
			int i = _next++;
			Gore g = Main.gore[i];
			g.active = true; g.type = Type; g.scale = Scale; g.position = Position;
			g.velocity = new Vector2(Velocity.X + (float)Main.rand.Next(-10, 11) * 0.1f, Velocity.Y + (float)Main.rand.Next(-10, 11) * 0.1f);
			return i;
		}
#include_gore
	}

	public class Main
	{
		public static UnifiedRandom rand;
		public static Dust[] dust = new Dust[6001];
		public static Gore[] gore = new Gore[601];
		public static int maxDustToDraw = 6000, maxTilesX, maxTilesY;
		public static Tile[,] tile;
		public static bool[] tileSolid = new bool[700], tileSolidTop = new bool[700], tileFrameImportant = new bool[700];
#include_hsl
	}

	public class Projectile
	{
		public Vector2 position; public int width, height; public float[] ai = new float[3];
		public Vector2 Center { get { return new Vector2(position.X + (float)(width / 2), position.Y + (float)(height / 2)); } }
		public Vector2 TopLeft { get { return position; } }
		public Vector2 BottomRight { get { return new Vector2(position.X + (float)width, position.Y + (float)height); } }
		public void RunAi147() { AI_147_Explosion(); }
		public void RunGround(float a, int b, int c, int d, int e, int f) { CreateGroundExplosion(a, b, c, d, e, f); }
		public void RunRainbow() { DoRainbowCrystalStaffExplosion(); }
#include_methods
	}

	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }

		const int W = 120, Hh = 90;

		static string Snapshot()
		{
			var sb = new StringBuilder();
			for (int i = 0; i <= 6000; i++)
			{
				Dust d = Main.dust[i];
				if (!d.active && i != 6000) continue;
				sb.Append(i).Append(':').Append(H.F(d.position.X)).Append(',').Append(H.F(d.position.Y)).Append(' ').Append(H.F(d.velocity.X)).Append(',').Append(H.F(d.velocity.Y))
					.Append(' ').Append(H.F(d.scale)).Append(' ').Append(H.F(d.fadeIn)).Append(' ').Append(d.noGravity ? 'g' : '-').Append(' ').Append(d.color.PackedValue.ToString("x")).Append(';');
			}
			for (int i = 0; i <= 600; i++)
			{
				Gore g = Main.gore[i];
				if (!g.active && i != 600) continue;
				sb.Append('G').Append(i).Append(':').Append(H.F(g.position.X)).Append(',').Append(H.F(g.position.Y)).Append(' ').Append(H.F(g.velocity.X)).Append(',').Append(H.F(g.velocity.Y)).Append(';');
			}
			int created = 0;
			for (int i = 0; i < W; i++) for (int j = 0; j < Hh; j++) if (Main.tile[i, j] != null) created++;
			sb.Append(" tiles ").Append(created);
			return sb.ToString();
		}

		static string Run(int method, ulong seed, bool native)
		{
			ulong keep = _s; _s = seed | 1;
			H.Native = native; H.Client = N(3) != 0;
			Main.rand = new UnifiedRandom(R());
			Dust.Reset(); Gore.Reset();
			if (N(4) == 0) { Main.dust[6000].velocity = new Vector2(N(9) - 4, N(9) - 4); Main.dust[6000].scale = N(5); }
			Main.maxTilesX = W - N(3); Main.maxTilesY = Hh - N(3);
			Main.tile = new Tile[W, Hh];
			for (int i = 0; i < W; i++) for (int j = 0; j < Hh; j++) if (N(9) != 0) Main.tile[i, j] = new Tile { type = (ushort)N(12), act = N(3) != 0 };
			for (int t = 0; t < 700; t++) { Main.tileSolid[t] = t % 3 != 0; Main.tileSolidTop[t] = t == 5; Main.tileFrameImportant[t] = t == 7; }
			var p = new Projectile { width = 4 + N(40), height = 4 + N(40), position = new Vector2(N(W * 16 + 200) - 100 + N(16) / 16f, N(Hh * 16 + 200) - 100 + N(16) / 16f) };
			int k = N(10);
			p.ai[0] = k < 7 ? k : k == 7 ? -1f : k == 8 ? 2.5f : 9f;
			if (method == 2) p.ai[0] = (N(4000) - 2000) / 997f;
			float spread = N(60) + 0.5f; int fl = N(8), df = N(120), ls = N(4), le = N(12), lj = 1 + N(3);
			_s = keep;
			H.Trace.Clear();
			string ret = "";
			try
			{
				if (method == 0) p.RunAi147();
				else if (method == 1) p.RunGround(spread, fl, df, ls, le, lj);
				else p.RunRainbow();
			}
			catch (Exception e)
			{
				while (e.InnerException != null) e = e.InnerException;
				ret = "threw " + e.GetType().Name;
			}
			return ret + " | " + string.Join(" | ", H.Trace.ToArray()) + " || " + Snapshot();
		}

		public static int Go()
		{
			if (!Terraria.PortDiag.ProjBurstBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, mismatches = 0;
			string[] names = { "AI_147_Explosion", "CreateGroundExplosion", "DoRainbowCrystalStaffExplosion" };
			int rounds = 20000;
			for (int round = 0; round < rounds; round++)
				for (int method = 0; method < 3; method++)
				{
					ulong seed = R();
					string a = Run(method, seed, false), b = Run(method, seed, true);
					cases++;
					if (a != b && mismatches++ < 6)
					{
						int at = 0; while (at < a.Length && at < b.Length && a[at] == b[at]) at++;
						int from = Math.Max(0, at - 300);
						Console.WriteLine("MISMATCH " + names[method] + " round " + round + " at " + at + "\n  managed ..." + a.Substring(from, Math.Min(600, a.Length - from)) + "\n  native  ..." + b.Substring(from, Math.Min(600, b.Length - from)));
					}
				}
			Console.WriteLine("native calls " + Terraria.PortDiag.ProjBurstBridge.Calls);
			Console.WriteLine("DONE cases " + cases + " mismatches " + mismatches);
			return mismatches == 0 ? 0 : 1;
		}

	}

	public static class EntryPoint { public static int Main() { return Program.Go(); } }
}
