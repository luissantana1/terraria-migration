// Plan 72, 10b-9h2c: differential harness for the native HitTile (the tile-damage buffer). tools/hit-tile-diff.sh pastes pristine HitTile.cs (without
// DrawFreshAnimations) with the rewriter's hooks guarded by H.Native, compiles the real HitTileBridge.cs in against the game's Mono BCL and FNA.dll,
// and runs on the game's Mono. Each case builds two identical buffers and runs the same random sequence of HitObject / AddDamage / Prune / Clear /
// UpdatePosition / TryFinding / TryClearingAndPruning / ClearThisTile on each (managed and native), comparing the return values, every draw of both
// random streams, the buffers, `order`, `bufferLocation` and `lastCrack` after every step.
using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Utilities;

namespace Terraria.PortDiag { internal static class PortDiagEnv { public static readonly bool RustLive = true; } }
namespace Terraria.Utilities
{
	public class UnifiedRandom
	{
		public static ulong Seed; public ulong State; public string Name;
		public UnifiedRandom() { State = (Seed += 7919) * 6364136223846793005UL + 1; Name = "hit"; }
		public UnifiedRandom(int seed) { State = (ulong)seed * 6364136223846793005UL + 3; Name = "hit2"; }
		ulong Step() { State = State * 6364136223846793005UL + 1442695040888963407UL; return State >> 11; }
		public int Next(int max) { int v = (int)(Step() % (ulong)max); H.T(Name + " " + max + "=" + v); return v; }
		public double NextDouble() { double d = (Step() & ((1UL << 53) - 1)) / (double)(1UL << 53); H.T(Name + " d" + BitConverter.DoubleToInt64Bits(d).ToString("x")); return d; }
	}
}
namespace Terraria
{
	public static class H { public static bool Native; public static List<string> Trace = new List<string>(); public static void T(string s) { Trace.Add(s); } }
	public class Tile { public bool act; public ushort wall; public bool active() { return act; } }
	public class Player { public bool active; public HitTile hitTile; }
	public static class Main { public static UnifiedRandom rand; public static Tile[,] tile = new Tile[64, 64]; public static Player[] player = new Player[256]; }
	public static class Utils
	{
#include_utils
	}
	public class SpriteBatch { }
#include_hittile
	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }
		static FieldInfo fOrder = typeof(HitTile).GetField("order", BindingFlags.Instance | BindingFlags.NonPublic), fLoc = typeof(HitTile).GetField("bufferLocation", BindingFlags.Instance | BindingFlags.NonPublic);
		static FieldInfo fRand = typeof(HitTile).GetField("rand", BindingFlags.Static | BindingFlags.NonPublic), fLast = typeof(HitTile).GetField("lastCrack", BindingFlags.Static | BindingFlags.NonPublic);
		public static long LowTtl;
		static string Dump(HitTile h)
		{
			for (int i = 0; i <= 500; i++) if (h.data[i].type != 0 && h.data[i].timeToLive > 0 && h.data[i].timeToLive < 13) { LowTtl++; break; }
			var sb = new StringBuilder();
			int[] o = (int[])fOrder.GetValue(h);
			for (int i = 0; i <= 500; i++) { var d = h.data[i]; if (d.type != 0 || d.damage != 0) sb.Append(i).Append(':').Append(d.X).Append(',').Append(d.Y).Append(',').Append(d.damage).Append(',').Append(d.type).Append(',').Append(d.timeToLive).Append(',').Append(d.crackStyle).Append(',').Append(d.animationTimeElapsed).Append(',').Append(BitConverter.ToInt32(BitConverter.GetBytes(d.animationDirection.X), 0)).Append(',').Append(BitConverter.ToInt32(BitConverter.GetBytes(d.animationDirection.Y), 0)).Append(';'); }
			sb.Append(" order");
			for (int i = 0; i <= 500; i++) sb.Append(' ').Append(o[i]);
			sb.Append(" loc ").Append(fLoc.GetValue(h)).Append(" last ").Append(fLast.GetValue(null));
			for (int i = 0; i <= 500; i++) sb.Append(h.data[i].crackStyle);
			return sb.ToString();
		}
		static string Run(ulong seed, bool native)
		{
			ulong keep = _s; _s = seed | 1;
			H.Native = native; H.Trace.Clear();
			UnifiedRandom.Seed = seed; fLast.SetValue(null, -1); fRand.SetValue(null, null);
			Main.rand = new UnifiedRandom((int)(seed & 0xffff)) { Name = "main" };
			for (int x = 0; x < 64; x++) for (int y = 0; y < 64; y++) Main.tile[x, y] = N(20) == 0 ? null : new Tile { act = N(3) != 0, wall = (ushort)(N(3) == 0 ? 0 : 1 + N(5)) };
			var h = new HitTile();
			var sb = new StringBuilder();
			int steps = 20 + N((seed & 1) != 0 ? 900 : 400);
			for (int s = 0; s < steps; s++)
			{
				int x = N(60) == 0 ? N(70) - 3 : N(64), y = N(60) == 0 ? N(70) - 3 : N(64), ty = 1 + N(2), id = N(10) == 0 ? N(520) - 10 : N(30);
				string r;
				try
				{
					int pick = (seed & 1) != 0 && N(10) < 8 ? 4 : N(9); // half the rounds prune-heavy, so entries live through every decay band
					switch (pick)
					{
					case 0: case 1:
					{
						int slot = h.HitObject(x, y, ty);
						r = "hit " + slot;
						if (N(10) < 7) r += " dmg " + h.AddDamage(slot, N(3) == 0 ? N(700) : N(120), true); // the game hits and damages together
						break;
					}
					case 2: case 3: r = "dmg " + h.AddDamage(N(2) == 0 ? (int)fLoc.GetValue(h) : id, N(4) == 0 ? N(700) : N(120) - 10, N(6) != 0); break;
					case 4: h.Prune(); r = "prune"; break;
					case 5: h.Clear(id); r = "clear"; break;
					case 6: h.UpdatePosition(id, x, y); r = "pos"; break;
					case 7: r = "find " + h.TryFinding(x, y, ty) + (N(2) == 0 ? "" : ""); h.TryClearingAndPruning(x, y, ty); break;
					default: h.ClearThisTile(x, y); r = "clearthis"; break;
					}
				}
				catch (Exception e) { while (e.InnerException != null) e = e.InnerException; r = "threw " + e.GetType().Name; }
				sb.Append(r).Append(" | ").Append(string.Join(",", H.Trace.ToArray())).Append(" || ").Append(Dump(h)).Append('\n');
				H.Trace.Clear();
			}
			_s = keep;
			return sb.ToString();
		}
		public static int Go()
		{
			if (!Terraria.PortDiag.HitTileBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, bad = 0;
			for (int round = 0; round < 1500; round++)
			{
				ulong seed = R();
				string a = Run(seed, false), b = Run(seed, true);
				cases++;
				if (a != b && bad++ < 5)
				{
					string[] la = a.Split('\n'), lb = b.Split('\n');
					for (int k = 0; k < Math.Min(la.Length, lb.Length); k++) if (la[k] != lb[k]) { Console.WriteLine("MISMATCH round " + round + " step " + k + "\n  vanilla " + la[k].Substring(0, Math.Min(700, la[k].Length)) + "\n  native  " + lb[k].Substring(0, Math.Min(700, lb[k].Length))); break; }
				}
			}
			Console.WriteLine("native calls " + Terraria.PortDiag.HitTileBridge.Calls + " low-ttl dumps " + LowTtl);
			Console.WriteLine("DONE cases " + cases + " mismatches " + bad);
			return bad == 0 ? 0 : 1;
		}
	}
	public static class EntryPoint { public static int Main() { return Program.Go(); } }
}
