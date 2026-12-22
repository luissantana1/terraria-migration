// Plan 72, 10b-9g2: differential harness for the native Player.TryPlacingAGolfBallNearANearbyTee (with GetPreferredGolfBallToUse),
// GolfHelper.IsPlayerHoldingClub, and GolfHelper.ContactListener.PutBallInCup_TextAndEffects / EmitGolfballExplosion. tools/golf-diff.sh pastes the
// pristine text into the stubs (with the rewriter's hooks guarded by H.Native, plus the Utils helpers, Main.hslToRgb/hue2rgb, Dust.NewDustPerfect,
// Framing.GetTileSafely, WorldGen.InWorld, Collision.InTileBounds), compiles the real GolfTeeBridge.cs and ProjBurstBridge.cs in against the game's
// Mono BCL and FNA.dll, and runs on the game's Mono. Each case compares every Main.rand draw, every managed call (logged) and the final dust,
// tiles and projectile table.
using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.GameContent.Golf;
using Terraria.ID;
using Terraria.Localization;

namespace Terraria.PortDiag
{
	internal static class PortDiagEnv { public static readonly bool RustLive = true; }
}

namespace Terraria.Localization
{
	public class NetworkText
	{
		public string K;
		public static NetworkText FromKey(string key, params object[] s) { var sb = new StringBuilder(key); foreach (object o in s) sb.Append('|').Append(o is NetworkText n ? n.K : o.ToString()); return new NetworkText { K = sb.ToString() }; }
	}
	public class LocalizedText { public string Key; }
}

namespace Terraria.Chat
{
	public static class ChatColors { public static readonly Color ServerMessage = new Color(255, 240, 20); }
	public static class ChatHelper { public static void DisplayMessage(NetworkText text, Color color, byte messageAuthor) { H.T("chat " + text.K + " " + color.PackedValue.ToString("x") + " " + messageAuthor); } }
}

namespace Terraria.Audio
{
	public struct SoundStyle { public int Id; }
	public static class SoundEngine { public static void PlaySound(SoundStyle s, Vector2? position = null) { H.T("sound " + s.Id + " " + position); } }
}

namespace Terraria.DataStructures
{
	public interface IEntitySource { }
	public class TileSrc : IEntitySource { public int X, Y; }
	public class TileReachCheckSettings
	{
		public static readonly TileReachCheckSettings Simple = new TileReachCheckSettings();
		public void GetTileRegion(Player player, out int LX, out int LY, out int HX, out int HY, int TB = 0)
		{
			H.T("region");
			LX = (int)(player.position.X / 16f) - player.reach; HX = (int)(player.position.X / 16f) + player.reach; LY = (int)(player.position.Y / 16f) - player.reach; HY = (int)(player.position.Y / 16f) + player.reach;
		}
	}
}

namespace Terraria.ID
{
	public static class SoundID { public static readonly SoundStyle Item129 = new SoundStyle { Id = 129 }; }
	public static class ProjectileID { public static class Sets { public static bool[] IsAGolfBall = new bool[1200]; } }
}

namespace Terraria.GameContent.Golf
{
	public static class GolfHelper
	{
#include_golfhelper
		public class ContactListener
		{
#include_contact
		}
	}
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

	public static class Lang { public static LocalizedText GetProjectileName(int type) { return new LocalizedText { Key = "ProjectileName.P" + type }; } }

	public class Tile { public ushort type; public bool act; public bool active() { return act; } }

	public static class Framing
	{
#include_framing
	}

	public static class WorldGen
	{
#include_inworld
		public static int KillTile_GetTileDustAmount(bool fail, Tile tileCache) { return 0; }
		public static int KillTile_MakeTileDust(int i, int j, Tile tileCache) { return 6000; }
	}

	public static class Collision
	{
#include_collision
	}

	public class Item { public int type, shoot; public bool IsAir { get { return type == 0; } } }

	public class Player
	{
		public int whoAmI, selectedItem, width = 20, height = 42, reach;
		public float gravDir = 1f;
		public string name = "p";
		public Vector2 position;
		public Item[] inventory = new Item[58];
		public Item[] armor = new Item[20];
		public bool[] usable = new bool[20];
		public Item HeldItem { get { return selectedItem < 0 ? null : inventory[selectedItem]; } }
		public bool IsItemSlotUnlockedAndUsable(int slot) { return usable[slot]; }
		public Item GetEffectiveArmor(int slot) { return armor[slot]; }
		public IEntitySource GetProjectileSource_TileInteraction(int tileCoordsX, int tileCoordsY) { return new TileSrc { X = tileCoordsX, Y = tileCoordsY }; }
#include_player
	}

	public class Projectile
	{
		public int type, owner, width, height; public bool active; public Vector2 position; public float[] ai = new float[3];
		public Vector2 Center { get { return new Vector2(position.X + (float)(width / 2), position.Y + (float)(height / 2)); } }
		public void Kill() { H.T("kill " + type + " " + owner + " " + active); active = false; }
		public static int NewProjectile(IEntitySource spawnSource, float X, float Y, float SpeedX, float SpeedY, int Type, int Damage, float KnockBack, int Owner = -1, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f)
		{
			var s = (TileSrc)spawnSource;
			H.T("newproj src " + s.X + "," + s.Y + " " + H.F(X) + "," + H.F(Y) + " " + SpeedX + "," + SpeedY + " t" + Type + " " + Damage + " " + KnockBack + " o" + Owner + " " + ai0 + "," + ai1 + "," + ai2);
			return 0;
		}
	}

	public class Dust
	{
		public Vector2 position, velocity; public float fadeIn, scale; public bool noGravity, active; public Color color; public int type, alpha, dustIndex;
		static int _next;
		public static void Reset() { _next = 0; for (int i = 0; i <= 6000; i++) Main.dust[i] = new Dust { dustIndex = i }; }
		public static int NewDust(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)
		{
			H.T("newdust " + H.F(Position.X) + "," + H.F(Position.Y) + " t" + Type + " a" + Alpha + " c" + newColor.PackedValue.ToString("x") + " sc" + H.F(Scale));
			if (!H.Client || _next >= 5990) return 6000;
			int i = _next++;
			Dust d = Main.dust[i];
			d.active = true; d.type = Type; d.alpha = Alpha; d.color = newColor; d.noGravity = false; d.fadeIn = 0f;
			d.position = new Vector2(Position.X + Main.rand.Next(Width - 4 + 1) + 4f, Position.Y + Main.rand.Next(Height - 4 + 1) + 4f);
			d.velocity = new Vector2((float)Main.rand.Next(-20, 21) * 0.1f + SpeedX, (float)Main.rand.Next(-20, 21) * 0.1f + SpeedY);
			d.scale = 1f + (float)Main.rand.Next(-20, 21) * 0.01f; d.scale *= Scale;
			return i;
		}
		public static Dust CloneDust(int i) { return Main.dust[i]; }
#include_dust
	}

	public class Gore { public Vector2 position, velocity; public static int NewGore(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f) { return 600; } }

	public class Main
	{
		public static UnifiedRandom rand;
		public static Dust[] dust = new Dust[6001];
		public static Gore[] gore = new Gore[601];
		public static Projectile[] projectile = new Projectile[1000];
		public static Player[] player = new Player[256];
		public static int maxDustToDraw = 6000, maxTilesX, maxTilesY, maxProjectiles = 1000, mouseX, mouseY, screenHeight;
		public static Vector2 screenPosition;
		public static Tile[,] tile;
		public static bool[] tileSolid = new bool[700], tileSolidTop = new bool[700], tileFrameImportant = new bool[700];
#include_hsl
	}

	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }
		const int W = 80, Hh = 60;

		static Player Setup(ulong seed)
		{
			ulong keep = _s; _s = seed | 1;
			Main.rand = new UnifiedRandom(R());
			H.Client = N(3) != 0;
			Dust.Reset();
			Main.maxTilesX = N(6) == 0 ? 15 : W - N(3); Main.maxTilesY = N(6) == 0 ? 15 : Hh - N(3);
			Main.tile = new Tile[W, Hh];
			int cx = N(W), cy = N(Hh);
			for (int i = 0; i < W; i++) for (int j = 0; j < Hh; j++) if (N(10) != 0) Main.tile[i, j] = new Tile { type = (ushort)(Math.Abs(i - cx) <= 3 && Math.Abs(j - cy) <= 3 && N(4) == 0 ? 494 : N(500)), act = N(4) != 0 };
			for (int t = 0; t < 1200; t++) ProjectileID.Sets.IsAGolfBall[t] = t == 721 || (t >= 739 && t <= 748) || t % 97 == 0;
			for (int i = 0; i < 1000; i++) Main.projectile[i] = new Projectile { type = N(3) == 0 ? 721 + N(30) : N(1200), owner = N(4), active = N(2) == 0 };
			var p = new Player { whoAmI = N(4), gravDir = N(4) == 0 ? -1f : 1f, position = new Vector2(cx * 16 + N(200) - 100 + N(16) / 16f, cy * 16 + N(200) - 100), reach = N(12), selectedItem = N(8) == 0 ? -1 : N(10) };
			int[] shoots = { 0, 721, 739, 745, 5, 97, 194, 300 };
			for (int i = 0; i < 58; i++) p.inventory[i] = N(3) == 0 ? new Item() : new Item { type = N(3) == 0 ? 4587 + N(14) : 1 + N(5000), shoot = shoots[N(shoots.Length)] };
			for (int i = 0; i < 20; i++) { p.armor[i] = N(3) == 0 ? new Item() : new Item { type = 1 + N(100), shoot = shoots[N(shoots.Length)] }; p.usable[i] = N(2) == 0; }
			if (p.selectedItem >= 0 && N(5) == 0) p.inventory[p.selectedItem] = null;
			Main.screenPosition = new Vector2(N(1000) + N(8) / 8f, N(800) + N(4) / 4f); Main.mouseX = N(1920); Main.mouseY = N(1080); Main.screenHeight = 1080;
			if (N(3) == 0 && cx > 2 && cx < W - 3 && cy > 2 && cy < Hh - 3)
			{
				// Two tees at the same distance from the cursor (a tie: the first found wins).
				for (int i = cx - 2; i <= cx + 2; i++) for (int j = cy - 2; j <= cy + 2; j++) if (Main.tile[i, j] != null) Main.tile[i, j].type = 1;
				Main.tile[cx - 1, cy] = new Tile { type = 494, act = true }; Main.tile[cx + 1, cy] = new Tile { type = 494, act = true };
				Main.screenPosition = Vector2.Zero; Main.mouseX = cx * 16 + 8; Main.mouseY = cy * 16 + 8; p.gravDir = 1f;
				p.position = new Vector2(cx * 16, cy * 16); p.reach = 5;
			}
			for (int i = 0; i < 256; i++) Main.player[i] = new Player { name = "pl" + i };
			_s = keep;
			return p;
		}

		static string Snapshot()
		{
			var sb = new StringBuilder();
			for (int i = 0; i <= 6000; i++)
			{
				Dust d = Main.dust[i];
				if (!d.active && i != 6000) continue;
				sb.Append(i).Append(':').Append(H.F(d.position.X)).Append(',').Append(H.F(d.position.Y)).Append(' ').Append(H.F(d.velocity.X)).Append(',').Append(H.F(d.velocity.Y)).Append(' ').Append(H.F(d.scale)).Append(' ').Append(H.F(d.fadeIn)).Append(d.noGravity ? 'g' : '-').Append(d.color.PackedValue.ToString("x")).Append(';');
			}
			int made = 0; for (int i = 0; i < W; i++) for (int j = 0; j < Hh; j++) if (Main.tile[i, j] != null) made++;
			sb.Append(" tiles ").Append(made).Append(" proj ");
			for (int i = 0; i < 1000; i++) sb.Append(Main.projectile[i].active ? '1' : '0');
			return sb.ToString();
		}

		static string Run(int method, ulong seed, bool native)
		{
			H.Native = native;
			Player p = Setup(seed);
			ulong keep = _s; _s = (seed * 31) | 1;
			float px = N(W * 16 + 64) - 32 + N(16) / 16f, py = N(Hh * 16 + 64) - 32;
			if (Main.screenPosition.X == 0f && Main.screenPosition.Y == 0f) { px = Main.mouseX; py = Main.mouseY; }
			int hx = N(W), hy = N(Hh), plr = N(4), hits = N(4), projid = 721 + N(20);
			_s = keep;
			H.Trace.Clear();
			string ret = "";
			try
			{
				switch (method)
				{
				case 0: ret = p.TryPlacingAGolfBallNearANearbyTee(new Vector2(px, py)).ToString(); break;
				case 1: ret = GolfHelper.IsPlayerHoldingClub(hits == 0 ? null : p).ToString(); break;
				case 2: GolfHelper.ContactListener.EmitGolfballExplosion(new Vector2(px, py)); break;
				case 3: GolfHelper.ContactListener.PutBallInCup_TextAndEffects(new Point(hx, hy), plr, hits, projid); break;
				}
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
			if (!Terraria.PortDiag.GolfTeeBridge.Live || !Terraria.PortDiag.ProjBurstBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, mismatches = 0, placed = 0;
			string[] names = { "TryPlacingAGolfBallNearANearbyTee", "IsPlayerHoldingClub", "EmitGolfballExplosion", "PutBallInCup_TextAndEffects" };
			for (int round = 0; round < 8000; round++)
				for (int method = 0; method < 4; method++)
				{
					ulong seed = R();
					string a = Run(method, seed, false), b = Run(method, seed, true);
					cases++;
					if (a.StartsWith("True")) placed++;
					if (a != b && mismatches++ < 6)
					{
						int at = 0; while (at < a.Length && at < b.Length && a[at] == b[at]) at++;
						int from = Math.Max(0, at - 250);
						Console.WriteLine("MISMATCH " + names[method] + " round " + round + " at " + at + "\n  managed ..." + a.Substring(from, Math.Min(500, a.Length - from)) + "\n  native  ..." + b.Substring(from, Math.Min(500, b.Length - from)));
					}
				}
			Console.WriteLine("native calls tee " + Terraria.PortDiag.GolfTeeBridge.CallsTee + " club " + Terraria.PortDiag.GolfTeeBridge.CallsClub + " golf bursts " + Terraria.PortDiag.ProjBurstBridge.GolfCalls);
			Console.WriteLine("DONE cases " + cases + " placed or true " + placed + " mismatches " + mismatches);
			return mismatches == 0 ? 0 : 1;
		}
	}

	public static class EntryPoint { public static int Main() { return Program.Go(); } }
}
