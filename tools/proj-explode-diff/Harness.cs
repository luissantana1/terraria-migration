// Plan 72, 10b-9f part 1: differential harness for the native Projectile.Kill_ExplodeTiles, ExplodeTiles, ShouldWallExplode, CanExplodeTile and
// ExplodeCrackedTiles. tools/proj-explode-diff.sh pastes the pristine method text into the Projectile stub with the rewriter's hooks (guarded by
// H.Native); the real csharp/common/PortDiag/ProjExplodeBridge.cs is compiled in. Each case builds a random small world and projectile, runs the
// managed bodies (H.Native false) and the native ones (H.Native true) from the same state, and compares the trace (every Main.rand draw, KillTile,
// KillWall, PlaceTile, SlopeTile, Convert, SendData, RequestNewItem, sound, dust, CurrentlyMining, an exception and where it came), the return
// values and the final world.
using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent.Achievements;
using Terraria.ID;
using Terraria.Localization;

namespace Microsoft.Xna.Framework
{
	public struct Vector2
	{
		public float X, Y;
		public Vector2(float x, float y) { X = x; Y = y; }
		public static Vector2 Zero => new Vector2(0f, 0f);
		public static Vector2 operator +(Vector2 a, Vector2 b) => new Vector2(a.X + b.X, a.Y + b.Y);
		public static Vector2 operator -(Vector2 a, Vector2 b) => new Vector2(a.X - b.X, a.Y - b.Y);
		public float Length() => (float)Math.Sqrt(X * X + Y * Y);
		public override string ToString() => X.ToString("R") + "," + Y.ToString("R");
	}
	public struct Point { public int X, Y; public Point(int x, int y) { X = x; Y = y; } }
}

namespace Terraria.PortDiag
{
	internal static class PortDiagEnv { public static readonly bool RustLive = true; }
}

namespace Terraria.Localization { public class NetworkText { } }

namespace Terraria.DataStructures { public interface IEntitySource { } public class DropSource : IEntitySource { } }

namespace Terraria.Audio
{
	public struct SoundStyle { public int Id; }
	public static class SoundEngine { public static void PlaySound(SoundStyle s, Vector2? position = null) => H.T("sound " + s.Id + " " + position); }
}

namespace Terraria.GameContent.Achievements
{
	public static class AchievementsHelper
	{
		static bool _m;
		public static bool CurrentlyMining { get => _m; set { _m = value; H.T("mining " + value); } }
	}
}

namespace Terraria.ID
{
	public static class SoundID { public static readonly SoundStyle Item127 = new SoundStyle { Id = 127 }; }
	public static class TileID
	{
		public static class Sets
		{
			public static bool[] BasicChest = new bool[700];
			public static bool[] CrackedBricks = new bool[700];
		}
	}
}

namespace Terraria
{
	public enum NewItemOwnership { None, ReserveForLocalPlayer }
	public delegate void NewItemModifier(Item item);

	public static class H
	{
		public static bool Native;
		public static List<string> Trace = new List<string>();
		public static void T(string s) => Trace.Add(s);
	}

	public class UnifiedRandom
	{
		public ulong State;
		public UnifiedRandom(ulong seed) { State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		public int Next(int max)
		{
			State = State * 6364136223846793005UL + 1442695040888963407UL;
			int v = max <= 0 ? 0 : (int)((State >> 33) % (ulong)max);
			H.T("rand " + max + "=" + v);
			return v;
		}
	}

	public class Tile
	{
		public ushort type, wall; public short frameY; public bool act, half, inact; public byte slp;
		public bool active() => act;
		public bool nactive() => act && !inact;
		public bool halfBrick() => half;
		public byte slope() => slp;
	}

	public class Entity
	{
		public int whoAmI, width, height;
		public Vector2 position, velocity;
		public Vector2 Center => new Vector2(position.X + (float)(width / 2), position.Y + (float)(height / 2));
	}

	public class Player : Entity
	{
		public static byte FindClosest(Vector2 Position, int Width, int Height) { H.T("findclosest " + Position + " " + Width + " " + Height); return 0; }
	}

	public class NPC { public static bool downedGolemBoss; }

	public class Item
	{
		public static void RequestNewItem(IEntitySource source, Vector2 center, int type, int stack = 1, int prefix = 0, NewItemOwnership ownership = NewItemOwnership.None, Vector2? velocity = null, NewItemModifier modifier = null)
			=> H.T("item " + center + " " + type + "x" + stack + " p" + prefix + " " + ownership + " v" + (velocity.HasValue ? velocity.Value.ToString() : "null"));
	}

	public class Dust { public static int NewDust(Vector2 Position, int Width, int Height, int Type) { H.T("dust " + Position + " " + Width + "," + Height + " " + Type); return 0; } }

	public static class NetMessage
	{
		public static void SendData(int msgType, int remoteClient = -1, int ignoreClient = -1, NetworkText text = null, int number = 0, float number2 = 0f, float number3 = 0f, float number4 = 0f, int number5 = 0, int number6 = 0, int number7 = 0)
			=> H.T("send " + msgType + " " + number + " " + number2 + " " + number3 + " " + number4);
	}

	public static class WorldGen
	{
		public static void KillTile(int i, int j, bool fail = false, bool effectOnly = false, bool noItem = false)
		{
			H.T("killtile " + i + "," + j);
			Tile t = Main.tile[i, j];
			if (t != null && (i + j) % 7 != 0) t.act = false;
		}
		public static void KillWall(int i, int j, bool fail = false)
		{
			H.T("killwall " + i + "," + j);
			Tile t = Main.tile[i, j];
			if (t != null && (i * 3 + j) % 5 != 0) t.wall = 0;
		}
		public static bool PlaceTile(int i, int j, int Type, bool mute = false, bool forced = false, int plr = -1, int style = 0)
		{
			H.T("place " + i + "," + j + " " + Type + " " + mute + " " + forced);
			Tile t = Main.tile[i, j];
			if (t == null || (i + j) % 3 == 0) return false;
			t.act = true; t.type = (ushort)((i + j) % 3 == 1 ? Type : Type + 1);
			return (i + 2 * j) % 4 != 0;
		}
		public static bool SlopeTile(int i, int j, int slope = 0, bool noEffects = false, bool quiet = true) { H.T("slope " + i + "," + j); return true; }
		public static bool BlockBelowMakesSandFall(int i, int j) { H.T("sandfall " + i + "," + j); return (i * j) % 4 == 0; }
		public static bool SolidTile3(int i, int j) { H.T("solid3 " + i + "," + j); return (i + 2 * j) % 3 == 0; }
		public static void Convert(int i, int j, int conversionType, int size, bool tiles = true, bool walls = true) => H.T("convert " + i + "," + j + " " + conversionType + " " + size);
	}

	public partial class Main
	{
		public static UnifiedRandom rand;
		public static Tile[,] tile;
		public static int maxTilesX, maxTilesY, myPlayer, netMode, underworld;
		public static int UnderworldLayer => underworld;
		public static bool getGoodWorld, tenthAnniversaryWorld, remixWorld, hardMode;
		public static bool[] tileDungeon = new bool[700];
		public static Player[] player = new Player[256];
		public static readonly Point MaxWorldViewSize = new Point(1920, 1200);
	}

	public partial class Projectile : Entity
	{
		public int type, aiStyle, owner, damage;
		public bool noDropItem;
		public float[] ai = new float[3];
		public IEntitySource GetItemSource_DropAsItem() => new DropSource();
#include_methods
	}

	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) => (int)(R() % (ulong)n);
		static bool B(int oneIn) => N(oneIn) == 0;

		static readonly int[] Types = { 28, 29, 37, 108, 136, 137, 138, 142, 143, 144, 339, 341, 470, 516, 519, 637, 716, 718, 780, 781, 782, 804, 783, 863, 796, 797, 798, 809, 102, 1086, 1087, 30, 517, 397, 588, 736, 737, 738, 109, 31, 42, 56, 65, 67, 68, 71, 39, 1081, 40, 179, 241, 354, 411, 412, 413, 414, 812, 171, 475, 505, 506, 12, 155, 861, 69, 70, 621, 773, 1002, 1, 5 };
		static readonly int[] TileTypes = { 0, 1, 2, 26, 88, 121, 150, 211, 226, 237, 248, 346, 470, 504, 685, 107, 108, 111, 221, 222, 223, 37, 58, 77, 48, 232, 137, 314, 421, 422, 41, 21, 53, 59, 30, 5 };

		const int W = 48, Hh = 48;
		static ulong _caseSeed;

		static void World(ulong seed)
		{
			ulong keep = _s; _s = seed | 1;
			Main.maxTilesX = W - 2 - N(3); Main.maxTilesY = Hh - 2 - N(3); Main.underworld = N(Hh);
			Main.tile = new Tile[W, Hh];
			for (int i = 0; i < W; i++)
				for (int j = 0; j < Hh; j++)
				{
					if (B(40)) continue; // a null entry
					var t = new Tile { type = (ushort)TileTypes[N(TileTypes.Length)], act = !B(3), half = B(6), inact = B(10), slp = (byte)(B(5) ? N(5) : 0), frameY = (short)(18 * N(6)) };
					t.wall = (ushort)(B(3) ? 0 : B(15) ? 350 : 1 + N(4));
					Main.tile[i, j] = t;
				}
			for (int i = 0; i < 700; i++) { Main.tileDungeon[i] = i == 41 || i == 43; TileID.Sets.BasicChest[i] = i == 21; TileID.Sets.CrackedBricks[i] = i == 481 || i == 30 || i == 2; }
			Main.getGoodWorld = B(2); Main.tenthAnniversaryWorld = B(2); Main.remixWorld = B(3); Main.hardMode = B(2); NPC.downedGolemBoss = B(2);
			Main.netMode = N(3); Main.myPlayer = N(2) == 0 ? 0 : 255;
			for (int i = 0; i < 256; i++) Main.player[i] = new Player { position = new Vector2(N(2400), N(800)), width = 20, height = 42 };
			Main.rand = new UnifiedRandom(R());
			_s = keep;
		}

		static Projectile Proj(ulong seed)
		{
			ulong keep = _s; _s = seed | 1;
			var p = new Projectile
			{
				type = Types[N(Types.Length)], owner = N(3) == 0 ? 255 : 0, damage = N(1000), noDropItem = B(5), width = 4 + N(30), height = 4 + N(30),
				position = new Vector2((float)(N(W * 16 + 64) - 32) + N(16) / 16f, (float)(N(Hh * 16 + 64) - 32) + N(16) / 16f),
				velocity = new Vector2(N(21) - 10 + N(4) / 4f, N(21) - 10),
			};
			p.aiStyle = N(3) == 0 ? 10 : N(20);
			p.ai[0] = N(4); p.ai[1] = B(3) ? 0f : N(14) - 1 + N(2) / 2f; p.ai[2] = N(6) - 1 + N(3) / 3f; // finite: (int)NaN differs between .NET (0) and the game's Mono (int.MinValue, as cs_int)
			_s = keep;
			return p;
		}

		static string Snapshot()
		{
			var sb = new StringBuilder();
			for (int i = 0; i < W; i++)
				for (int j = 0; j < Hh; j++)
				{
					Tile t = Main.tile[i, j];
					if (t == null) { sb.Append('n'); continue; }
					sb.Append(t.act ? 'a' : '.').Append(t.type).Append('/').Append(t.wall).Append(' ');
				}
			return sb.ToString();
		}

		static string Run(int method, ulong worldSeed, ulong projSeed, int[] args, bool native)
		{
			H.Native = native;
			World(worldSeed);
			Projectile p = Proj(projSeed);
			H.Trace.Clear();
			string ret = "";
			try
			{
				var spot = new Vector2(args[0] + args[1] / 7f, args[2] + args[3] / 5f);
				switch (method)
				{
				case 0: p.Kill_ExplodeTiles(); break;
				case 1: p.ExplodeTiles(spot, args[4], args[5], args[6], args[7], args[8], args[9] != 0, args[10] != 0); break;
				case 2: ret = p.ShouldWallExplode(spot, args[4], args[5], args[6], args[7], args[8]).ToString(); break;
				case 3: ret = p.CanExplodeTile(args[5], args[7], args[10] != 0).ToString(); break;
				case 4: p.ExplodeCrackedTiles(spot, args[4], args[5], args[6], args[7], args[8]); break;
				}
			}
			catch (Exception e)
			{
				// The native side wraps the managed exception; compare the innermost type.
				while (e.InnerException != null) e = e.InnerException;
				ret = "threw " + e.GetType().Name;
			}
			return ret + " | " + string.Join(" | ", H.Trace) + " || " + Snapshot();
		}

		public static int Go()
		{
			if (!Terraria.PortDiag.ProjExplodeBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, mismatches = 0, writes = 0, threw = 0;
			string[] names = { "Kill_ExplodeTiles", "ExplodeTiles", "ShouldWallExplode", "CanExplodeTile", "ExplodeCrackedTiles" };
			for (int round = 0; round < 160000; round++)
				for (int method = 0; method < 5; method++)
				{
					if (method != 0 && round % 4 != 0) continue;
					ulong ws = R(), ps = R();
					int[] a = { N(W * 16), N(7), N(Hh * 16), N(5), N(8), N(W) - 2, N(W) + 1, N(Hh) - 2, N(Hh) + 1, N(2), N(2) };
					if (a[6] < a[5]) a[6] = a[5]; if (a[8] < a[7]) a[8] = a[7];
					string x = Run(method, ws, ps, a, false), y = Run(method, ws, ps, a, true);
					cases++;
					if (x.Contains("killtile") || x.Contains("killwall") || x.Contains("place") || x.Contains("item")) writes++;
					if (x.StartsWith("threw")) threw++;
					if (x != y && mismatches++ < 8)
						Console.WriteLine("MISMATCH " + names[method] + " round " + round + "\n  managed " + Cut(x) + "\n  native  " + Cut(y));
				}
			Console.WriteLine("native calls " + Terraria.PortDiag.ProjExplodeBridge.Calls);
			Console.WriteLine("DONE cases " + cases + " with a world write " + writes + " threw " + threw + " mismatches " + mismatches);
			return mismatches == 0 ? 0 : 1;
		}

		static string Cut(string s) { int k = s.IndexOf(" || "); return (k < 0 ? s : s.Substring(0, k)).Length > 1500 ? s.Substring(0, 1500) : (k < 0 ? s : s.Substring(0, k)); }
	}

	public static class EntryPoint { public static int Main() => Program.Go(); }
}
