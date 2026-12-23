// Plan 72, 10b-12b: differential harness for `chest_use`. tools/chest-use-diff.sh pastes the pristine methods into stubs, each with the rewriter's own
// hook statement guarded by H.Native; the real ChestUseBridge.cs is compiled in. It runs on the game's Mono with the real FNA.dll. Every case picks one
// entry, builds the same small world twice, runs the managed and the native path and compares the trace of effects (spawns, sounds, sends, draws), the
// result or exception, and every chest, item, tile, player and NPC field. Queries answer from a hash of their arguments and the case's salt.
using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Events;
using Terraria.ID;
using Terraria.Localization;
using Terraria.ObjectData;
using Terraria.PortDiag;
using Terraria.UI;

namespace Terraria.PortDiag { internal static class PortDiagEnv { public static readonly bool RustLive = true; } internal static class LinkedLocal { public static readonly bool Active = false; } }
namespace Terraria.Audio { public static class SoundEngine { public static void PlaySound(int t, int x = -1, int y = -1) { H.T("sound " + t + " " + x + "," + y); } } }
namespace Terraria.Chat
{
	public static class ChatColors { public static Color NPCTravel; }
	public static class ChatHelper { public static void BroadcastChatMessage(NetworkText t, Color c) { H.T("chat " + t); } }
}
namespace Terraria.Localization { public class NetworkText { string s; public static NetworkText FromKey(string k, params object[] a) { return new NetworkText { s = k + " " + string.Join(",", a) }; } public override string ToString() { return s; } } }
namespace Terraria.ID
{
	public static class TileID { public static class Sets { public static bool[] Campfires = new bool[760], Boulders = new bool[760], BasicChest = new bool[760]; } }
	public static class ItemID { public static class Sets { public static bool[] ItemsThatShouldNotBeInInventory = new bool[6000]; public static int[] ExtractinatorMode = new int[6000]; } }
	public static class ContentSamples { public static Dictionary<int, Item> ItemsByType = new Dictionary<int, Item>(); }
}
namespace Terraria.DataStructures
{
	public interface IEntitySource { }
	public class EntitySource_Wiring : IEntitySource { string s; public EntitySource_Wiring(int x, int y) { s = "wiring " + x + "," + y; } public override string ToString() { return s; } }
	public class EntitySource_OverfullChest : IEntitySource { string s; public EntitySource_OverfullChest(int x, int y, Chest c) { s = "overfull " + x + "," + y + " " + c.index; } public override string ToString() { return s; } }
	public struct Point16 { public short X, Y; public Point16(int x, int y) { X = (short)x; Y = (short)y; } }
}
namespace Terraria.ObjectData { public static class TileObjectData { public static void OriginToTopLeft(int type, int style, ref Point16 p) { p = new Point16(p.X - type % 3, p.Y - style % 2); } } }
namespace Terraria.UI { public static class ItemSorting { public static void SortInventory(Chest c, bool withSync, bool withFeedback) { H.T("sort " + c.index + withSync + withFeedback); } } }
namespace Terraria.GameContent
{
	public static class ExtractinatorHelper {
#include_extract
	}
}
namespace Terraria.GameContent.Achievements { public static class AchievementsHelper { public static void NotifyProgressionEvent(int e) { H.T("progress " + e); } } }
namespace Terraria.GameContent.Events
{
	public static class DD2Event
	{
#include_dd2
	}
}
namespace Terraria
{
	public static class H
	{
		public static bool Native; public static long Salt; public static List<string> Trace = new List<string>(); public static SortedDictionary<string, int> Seen = new SortedDictionary<string, int>();
		public static void T(string s) { Trace.Add(s); string k = s.Split(' ')[0]; int n; Seen.TryGetValue(k, out n); Seen[k] = n + 1; }
		public static string B(float f) { return BitConverter.ToInt32(BitConverter.GetBytes(f), 0).ToString(); }
		public static string V(Vector2 v) { return B(v.X) + "," + B(v.Y); }
		public static int Ask(int n, string what, params int[] v)
		{
			ulong h = (ulong)Salt * 0x9E3779B97F4A7C15UL + 1;
			foreach (char c in what) { h ^= c; h *= 0x100000001B3UL; }
			foreach (int i in v) { h ^= (uint)i; h *= 0x100000001B3UL; h ^= h >> 29; }
			h ^= h >> 31; h *= 0xBF58476D1CE4E5B9UL; h ^= h >> 27;
			return (int)(h % (ulong)n);
		}
	}
	public class Rng
	{
		ulong s; public Rng(ulong seed) { s = seed | 1; }
		public int Next(int n) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; int r = Program.Rare && s >> 62 != 0 ? 0 : (int)((s >> 8) % (ulong)n); H.T("rand " + n + "=" + r); return r; }
		public int Next(int a, int b) { return a + Next(b - a); }
	}
	public class Tile
	{
		public ushort type; public short frameX, frameY; public byte liquid; public bool act, off, half;
		public bool active() { return act; } public void active(bool active) { act = active; }
		public bool nactive() { return act && !off; } public void halfBrick(bool halfBrick) { half = halfBrick; }
	}
	public class Item
	{
		public int type, stack, maxStack, value, tag; public byte prefix; public bool newAndShiny;
		public bool IsAir { get { return type <= 0 || stack <= 0; } }
		public bool IsACoin { get { return type >= 71 && type <= 74; } }
		public static int Max(int t) { return t == 0 ? 0 : t >= 71 && t <= 73 ? 100 : t == 74 ? 9999 : t == 5356 ? 3 : 5 + t % 4; }
		public void SetDefaults(int t) { type = t; stack = t > 0 ? 1 : 0; prefix = 0; maxStack = Max(t); value = t == 71 ? 5 : t == 72 ? 500 : t == 73 ? 50000 : t == 74 ? 5000000 : t * 10; newAndShiny = true; }
		public void TurnToAir() { type = 0; stack = 0; prefix = 0; maxStack = 0; }
		public Item Clone() { Item i = (Item)MemberwiseClone(); i.tag += 1000; return i; }
		public static bool CanStack(Item a, Item b) { return a.type == b.type && a.prefix == b.prefix; }
		public static int NewItem(IEntitySource source, Vector2 center, int type) { H.T("newitem " + source + " at " + H.V(center) + " " + type); return 0; }
		public static int NewItem(IEntitySource source, int x, int y, int w, int h, int type, int stack, bool noBroadcast, int pfix) { H.T("newitem " + source + " " + x + "," + y + " " + w + "," + h + " " + type + "x" + stack + noBroadcast + pfix); return 0; }
		public override string ToString() { return type + "x" + stack + "/" + maxStack + "p" + prefix + "#" + tag + (newAndShiny ? "n" : ""); }
	}
	public class WorldItem
	{
		public Item inner = new Item(); public int playerIndexTheItemIsReservedFor; public Vector2 position; public int width, height, idx;
		public int type { get { return inner.type; } } public int stack { get { return inner.stack; } set { inner.stack = value; } } public int value { get { return inner.value; } }
		public bool active { get { return type != 0; } } public bool IsACoin { get { return inner.IsACoin; } }
		public Rectangle Hitbox { get { return new Rectangle((int)position.X, (int)position.Y, width, height); } } public Vector2 Center { get { return new Vector2(position.X + width / 2, position.Y + height / 2); } }
		public void TurnToAir() { inner.TurnToAir(); } public void SyncItem() { H.T("syncitem " + idx + " " + inner); }
	}
	public class Player { public bool active; public int chest = -1, width = 20, height = 42; public Vector2 position; }
	public class NPC
	{
		public static bool downedPlantBoss; public static int sWidth = 320, sHeight = 200, safeRangeX = 41, safeRangeY = 27;
		public bool active, townNPC, homeless, netUpdate; public int type, homeTileX, homeTileY, direction;
		public static IEntitySource GetSpawnSourceForTownSpawn() { return new EntitySource_Wiring(-1, -1); }
		public static int NewNPC(IEntitySource s, int x, int y, int type, int start) { H.T("newnpc " + s + " " + x + "," + y + " " + type + " " + start); if (H.Ask(30, "npcfail") == 0) throw new InvalidOperationException(); Main.npc[19] = new NPC { type = type, active = true, direction = 7 }; return 19; }
		public string GetFullNetName() { return "npc" + type; }
	}
	public static class NetMessage
	{
		public static void SendData(int m, int r = -1, int i = -1, NetworkText t = null, int n = 0, float a = 0f, float b = 0f, float c = 0f) { H.T("send " + m + " " + n + " " + H.B(a) + " " + H.B(b) + " " + H.B(c)); }
		public static void SendTravelShop(int r) { H.T("sendshop " + r); }
		public static void SendTileSquare(int who, int x, int y) { H.T("square " + x + "," + y); }
	}
	public static class Dust { public static int NewDust(Vector2 p, int w, int h, int type) { H.T("dust " + H.V(p) + " " + w + "," + h + " " + type); return 0; } }
	public static class Collision { public static bool SolidTiles(int a, int b, int c, int d) { for (int i = a; i <= b; i++) for (int j = c; j <= d; j++) if (WorldGen.SolidTile(i, j)) return true; return false; } }
	public static class Framing { public static Tile GetTileSafely(int x, int y) { if (Main.tile[x, y] == null) Main.tile[x, y] = new Tile(); return Main.tile[x, y]; } }
	public struct TileObject
	{
		public int xCoord, yCoord, type, style;
		public static bool CanPlace(int x, int y, int type, int style, int dir, out TileObject o, bool onlyCheck = false) { o = new TileObject { xCoord = x - 1, yCoord = y - 1, type = type, style = style }; H.T("canplace " + x + "," + y + " " + type + " " + style + " " + dir); return H.Ask(4, "can", x, y) != 0; }
		public static bool Place(TileObject o) { H.T("place " + o.xCoord + "," + o.yCoord + " " + o.type + " " + o.style); if (H.Ask(5, "nest") == 0) Chest.AfterPlacement_Hook(o.xCoord + 7, o.yCoord, o.type, o.style); if (H.Ask(30, "placefail") == 0) throw new InvalidOperationException(); return true; }
	}
	public static class Main
	{
		public static Rng rand; public static int myPlayer = 2, netMode, invasionType, invasionDelay, invasionSize, maxTilesX = 400, maxTilesY = 240; public static readonly int maxNPCs = 20; public static double worldSurface; public static bool hardMode; public static bool eclipse, dayTime;
		public static Tile[,] tile = new Tile[400, 240]; public static Chest[] chest = new Chest[8000]; public static Player[] player = new Player[256]; public static NPC[] npc = new NPC[20]; public static WorldItem[] item = new WorldItem[401];
		public static bool[] tileSolid = new bool[760], tileSolidTop = new bool[760];
	}
	public static class Utils
	{
		public static Vector2 ToVector2(this Point p) { return new Vector2(p.X, p.Y); }
#include_utils
	}
	public static class Projectile
	{
#include_projectile
	}
	public static class Minecart
	{
		public struct Customization { public float MinecartTextureWidth; public Vector2 MagnetOffset; }
		private static int[] _trackType;
		public static void SetTypes() { _trackType = new int[36]; for (int i = 0; i < 36; i++) _trackType[i] = i % 3; }
		public static bool FrameTrack(int i, int j, bool pound, bool mute = false) { H.T("frametrack " + i + "," + j + pound + mute); return true; }
#include_minecart
	}
	public static class Wiring
	{
		public static readonly Vector2 HopperGrabHitboxSize = new Vector2(192f);
		public static void HitSwitch(int x, int y) { H.T("switch " + x + "," + y); }
		private static bool CheckMech(int i, int j, int time) { H.T("mech " + i + "," + j + " " + time); return H.Ask(12, "mech") != 0; }
#include_wiring
	}
	public class Rooms { public bool HasRoom(int t, out Point p) { p = new Point(H.Ask(9, "roomx", t) + 196, H.Ask(5, "roomy", t) + 98); return H.Ask(2, "room", t) == 0; } }
	public static class WorldGen
	{
		public static int bestX, bestY; public static Rooms TownManager = new Rooms();
		public static bool SolidTile(int x, int y) { Tile t = Main.tile[x, y]; return t.act && !t.off && !t.half && Main.tileSolid[t.type] && !Main.tileSolidTop[t.type]; }
		public static bool SolidTile2(int x, int y) { Tile t = Main.tile[x, y]; return t.act && !t.off && !t.half && Main.tileSolid[t.type]; }
		public static bool InvalidTileForPilesOrSpeleothems(int x, int y) { return Main.tile[x, y].type % 5 == 1; }
#include_worldgen
	}
	public class Chest
	{
		public struct ItemTransferVisualizationSettings { public static ItemTransferVisualizationSettings Hopper = new ItemTransferVisualizationSettings { N = 3 }; public int N; }
		public string name = ""; public int maxItems, index, x, y; public Item[] item; private bool _itemsGotSet;
		private static Dictionary<Point, Chest> _chestsByCoords = new Dictionary<Point, Chest>();
		public static Dictionary<Point, Chest> All { get { return _chestsByCoords; } }
		public Chest(int index = 0, int x = 0, int y = 0, bool bank = false, int maxItems = 40) { this.index = index; this.x = x; this.y = y; this.maxItems = maxItems; item = new Item[maxItems]; }
		public void FillWithEmptyInstances() { for (int i = 0; i < maxItems; i++) item[i] = new Item(); _itemsGotSet = true; }
		public static void SetupTravelShop() { H.T("travelshop"); }
		public static void VisualizeChestTransfer(Vector2 p, Vector2 c, int type, ItemTransferVisualizationSettings s) { H.T("transfer " + H.V(p) + " " + H.V(c) + " " + type + " " + s.N); }
#include_chest
	}

	public static class Program
	{
		/// The drop table's draws: 0 three times out of four, so the rare rows run.
		public static bool Rare { get { return _entry == 17 && _a[2] == 0; } }
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }
		const int X = 200, Y = 100;
		static int[] _entries = { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 17, 18, 19, 20, 2, 5, 15, 16, 18, 18, 18, 1 };
		static int[] _solid = { 1, 2, 3, 19, 0 };
		static Item It(int t, int n) { var i = new Item(); i.SetDefaults(t); i.stack = t == 0 ? 0 : n; i.newAndShiny = N(2) == 0; return i; }
		static void Terrain()
		{
			int fill = 20 + N(400), sparse = N(3); // sparse 1: solid tiles only near the margins of the search; 2: none
			for (int x = 0; x < 400; x++) for (int y = 0; y < 240; y++) { Tile t = Main.tile[x, y] ?? (Main.tile[x, y] = new Tile()); t.act = sparse == 0 ? N(fill) == 0 : sparse == 1 && ((x < 14 || x > 386) ? N(30) == 0 : y < 14 && N(60) == 0); t.type = (ushort)_solid[N(5)]; t.off = N(6) == 0; t.half = false; t.frameX = t.frameY = 0; t.liquid = (byte)(N(12) == 0 ? 50 : 0); }
		}
		static int _entry; static int[] _a = new int[8]; static Chest _trap;
		static void Make(ulong seed)
		{
			ulong keep = _s; _s = seed; H.Salt = (long)R(); H.Trace.Clear(); Main.rand = new Rng(R());
			int e = _entry = _entries[N(_entries.Length)]; Main.netMode = N(3) == 0 ? 1 : N(2) * 2;
			Main.worldSurface = N(6) == 0 ? 60 : 90 + N(900) / 10.0; Main.eclipse = N(30) == 0; Main.dayTime = N(20) != 0; Main.invasionType = N(8) == 0 ? 1 : 0; Main.invasionDelay = N(2); Main.invasionSize = N(2) * 5; NPC.downedPlantBoss = N(3) != 0;
			WorldGen.bestX = WorldGen.bestY = 0;
			int fill = N(4), chestType = N(5) == 0 ? 467 : 21;
			if (e != 1 || N(2) == 0)
				for (int x = X - 30; x < X + 30; x++) for (int y = Y - 12; y < Y + 12; y++)
				{
					Tile t = Main.tile[x, y] = new Tile(); bool floor = y >= Y + 1 && N(15) != 0;
					t.act = floor || N(fill == 0 ? 6 : 200) == 0; t.type = (ushort)(floor ? (N(20) == 0 ? new[] { 138, 19, 26, 0 }[N(4)] : N(3) + 1) : N(e == 8 ? 300 : 9) == 0 ? 21 : N(8)); t.off = N(40) == 0; t.half = N(60) == 0; t.liquid = (byte)(N(30) == 0 ? 9 : 0); t.frameY = (short)(N(4) == 0 ? 18 : 0);
				}
			if (e == 1) for (int x = X - 14; x < X + 14; x++) for (int y = Y - 3; y <= Y; y++) if (N(12) == 0) { Main.tile[x, y].act = true; Main.tile[x, y].type = 19; }
			if (e == 3 || e == 8)
			{
				// one lone chest tile around the edge of the 50 x 16 search
				if (N(3) != 0) for (int x = X - 30; x < X + 30; x++) for (int y = Y - 12; y < Y + 12; y++) if (Main.tile[x, y].type == 21) Main.tile[x, y].type = 1;
				Tile t = Main.tile[X + new[] { -27, -26, -25, -24, 0, 22, 23, 24, 25 }[N(9)], Y + new[] { -10, -9, -8, -7, 0, 5, 6, 7, 8 }[N(9)]]; t.act = true; t.type = 21;
			}
			// a null tile of an earlier case must not stay
			for (int x = X - 32; x < X + 32; x++) for (int y = Y - 14; y < Y + 14; y++) if (Main.tile[x, y] == null) Main.tile[x, y] = new Tile();
			// chests: registered in both tables
			Array.Clear(Main.chest, 0, 8000); Chest.All.Clear();
			int count = e == 16 && N(2) == 0 ? 1 : N(12); if (N(150) == 0) count = 8000;
			for (int k = 0; k < count; k++)
			{
				int i = count == 8000 ? k : N(14); if (Main.chest[i] != null) continue;
				int cx = e == 16 && count == 1 ? X - 3 + N(10) : k == 0 ? X : k > 900 ? k : X - 6 + N(13), cy = e == 16 && count == 1 ? Y - 3 + N(10) : k == 0 ? Y : k > 900 ? 5 : Y - 5 + N(10); if (Chest.All.ContainsKey(new Point(cx, cy))) continue;
				var c = new Chest(i, cx, cy, false, k > 900 ? 1 : N(4) == 0 ? 3 : 8); c.FillWithEmptyInstances(); Main.chest[i] = c; Chest.All[new Point(cx, cy)] = c;
				int dense = N(4); for (int s = 0; s < c.maxItems; s++) { if (dense != 0 && N(dense + 1) != 0) { int t = new[] { 3822, 5346, 5356, 71, 72, 73, 74, 9, 10, 11 }[N(e == 18 ? 10 : 8)]; c.item[s] = It(t, N(9) == 0 ? 0 : 1 + N(Math.Min(Item.Max(t), 110))); c.item[s].prefix = (byte)(N(5) == 0 ? 1 : 0); } c.item[s].tag = s; if (N(400) == 0 && (e == 11 || e == 12 || e == 15)) c.item[s] = null; }
				if (N(3) != 0) for (int d = 0; d < 4; d++) { Tile t = Main.tile[Math.Min(cx + d % 2, 399), cy + d / 2]; t.act = true; t.type = (ushort)chestType; t.frameX = (short)(new[] { 0, 1, 2, 3, 4, 12, 13, 18, 22, 23, 27, 35, 36, 37, 38, 39, 40, 41 }[N(18)] * 36 + d % 2 * 18); t.frameY = (short)(d / 2 * 18); if (N(30) == 0) t.type++; }
			}
			for (int i = 0; i < 256; i++) { Player p = Main.player[i] ?? (Main.player[i] = new Player()); p.active = N(e == 1 ? 40 : 3) == 0; p.chest = N(e == 14 ? 20 : 150) == 0 ? N(14) : N(9) == 0 ? -2 : -1; p.position = new Vector2(N(6400) + N(8) / 8f, N(3000)); }
			if (N(3) == 0) Main.player[2].chest = N(14);
			if (e == 1)
				for (int i = 0; i < 20; i++) Main.npc[i] = new NPC { active = N(3) == 0, townNPC = N(3) != 0, homeless = N(3) == 0 || H.Salt % 3 == 0, type = N(300) == 0 ? 368 : N(8) == 0 ? 37 : 17 + N(5), homeTileX = X - 5 + N(10), homeTileY = Y + N(2) + (N(12) == 0 ? 60 : 1) };
			if (e == 18)
				for (int i = 0; i < 400; i++)
				{
					WorldItem w = Main.item[i] ?? (Main.item[i] = new WorldItem()); w.idx = i; w.inner = i < 30 && N(3) != 0 ? It(new[] { 71, 72, 73, 74, 9, 10, 11, 12, 58 }[N(9)], 1 + N(7)) : new Item(); w.inner.tag = 500 + i; w.inner.prefix = (byte)(N(6) == 0 ? 1 : 0);
					w.playerIndexTheItemIsReservedFor = N(5) == 0 ? 255 : 2; w.position = new Vector2(X * 16 + 16 - 130 + N(260) + N(8) / 8f, Y * 16 + 16 - 130 + N(260)); w.width = 8 + N(20); w.height = 8 + N(20);
				}
			Tile at = Main.tile[X, Y]; for (int i = 0; i < 8; i++) _a[i] = 0; _a[0] = X; _a[1] = Y; _trap = null;
			switch (e)
			{
			case 2: _a[2] = new[] { 14, 14, 88, 88, 186, 187, 26, 285, 286, 298, 299, 310, 361, 362, 363, 364, 582, 619, 215, 17, 77 }[N(21)]; _a[3] = _a[2] == 14 ? 24 + N(3) : N(4); if (N(50) == 0) { _a[0] = new[] { 4, 5, 395, 396 }[N(4)]; } if (N(50) == 0) { _a[1] = new[] { 4, 5, 235, 236 }[N(4)]; if (N(2) == 0) for (int x = X - 16; x < X + 6; x++) for (int y = 233; y < 240; y++) { Tile t = Main.tile[x, y] = new Tile(); t.act = y > _a[1]; t.type = 1; } } if (N(3) == 0) _a[0] += N(2) * 9 - 14; if (N(2) == 0 && _a[0] > 100 && _a[0] < 300) { _a[1] = Y; for (int x = _a[0] - 1; x <= _a[0] + 1; x++) { Main.tile[x, Y].act = Main.tile[x, Y - 1].act = false; } } if (N(2) == 0 && _a[0] > 100 && _a[0] < 300)
				{
					// a clear place over one kind of floor
					ushort floor = (ushort)new[] { 19, 19, 14, 26, 138, 1, 21 }[N(7)]; for (int x = _a[0] - 1; x <= _a[0] + 1; x++) { for (int y = _a[1] - 1; y <= _a[1]; y++) Main.tile[x, y].act = false; Tile t = Main.tile[x, _a[1] + 1]; t.act = true; t.type = floor; t.frameY = (short)(N(8) == 0 ? 18 : 0); t.off = N(9) == 0; t.half = floor == 19 && N(2) == 0; }
				}
				if (N(40) == 0) Main.tile[X, Y + 1] = null; break;
			case 3: _a[2] = new[] { 21, 467, 88 }[N(3)]; _a[3] = N(2); _a[4] = N(5); break;
			case 4: _a[2] = new[] { 21, 467 }[N(2)]; _a[3] = N(5); _a[4] = N(3) == 0 ? -1 : N(16); if (N(9) == 0) Main.tile[X + 1, Y] = null; break;
			case 5: case 6: if (N(40) == 0) Main.tile[X + N(2), Y + N(2)] = null; if (N(6) == 0) { _a[0] += N(5); _a[1] += N(5); } break;
			case 7: case 11: case 12: if (N(3) == 0) { _a[0] += N(5) - 2; _a[1] += N(5) - 2; } break;
			case 8: if (N(9) == 0) Main.tile[X, Y + 3] = null; break;
			case 9: _a[2] = new[] { 21, 467, 88 }[N(3)]; _a[3] = N(4); if (N(3) == 0) _a[0] -= 9; break;
			case 10: _a[2] = N(2) == 0 ? -1 : N(16); if (N(2) == 0) _a[0] += 8; break;
			case 13: { _a[2] = N(8) == 0 ? new[] { -1, 8000, 7999 }[N(3)] : N(14); if (_a[2] >= 0 && _a[2] < 14 && Main.chest[_a[2]] != null && N(4) != 0) { _a[0] = Main.chest[_a[2]].x; _a[1] = Main.chest[_a[2]].y; } break; }
			case 15: { var list = new List<Chest>(Chest.All.Values); _trap = list.Count == 0 ? new Chest(5, X, Y, false, 4) : list[N(Math.Min(list.Count, 9))]; if (list.Count == 0) _trap.FillWithEmptyInstances(); int s = N(_trap.maxItems); _trap.item[s] = It(5346, 1 + N(2)); if (N(3) == 0) for (int i = 0; i < _trap.maxItems; i++) if (i != s) _trap.item[i] = It(N(2) == 0 ? 5356 : 9, 3); _a[0] = _trap.index; _a[1] = s; _a[2] = N(32); _a[3] = N(32); break; }
			case 16: { _a[0] += 3 + N(3); _a[1] += N(3); Tile t = Main.tile[_a[0], _a[1]]; t.type = (ushort)(N(2) == 0 ? 219 : 642); t.frameX = (short)(N(9) * 18); t.frameY = (short)(N(3) * 18); break; }
			case 18: { int dx = N(2), dy = N(2); _a[0] += dx; _a[1] += dy; if (N(3) != 0) { Main.tile[X, Y].type = 21; Main.tile[X, Y].frameX = 36; } Tile t = Main.tile[_a[0], _a[1]]; t.frameX = (short)(36 + dx * 18); t.frameY = (short)(dy * 18); foreach (Player p in Main.player) if (N(4) != 0 && p.chest > -1) p.chest = -1; break; }
			case 17: _a[0] = N(10) - 1; _a[2] = N(3); _a[1] = N(2) == 0 ? 642 : 219; Main.hardMode = N(2) == 0; break;
			case 19: _a[0] = N(6000); _a[1] = N(3000); _a[2] = 20 + N(3); _a[3] = 42 + N(20); _a[4] = N(8); break;
			case 20: { Tile t = Main.tile[X, Y]; t.type = 314; t.frameX = (short)(N(9) == 0 ? -1 : N(36)); t.frameY = (short)(N(3) == 0 ? -1 : N(36)); break; }
			}
			_s = keep;
		}
		static object Call(Type t, string m, params object[] a) { return t.GetMethod(m, BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic).Invoke(null, a); }
		static string Go1()
		{
			int[] a = _a; object r = null;
			switch (_entry)
			{
			case 1: WorldGen.SpawnTravelNPC(); break;
			case 2: WorldGen.Place3x2(a[0], a[1], (ushort)a[2], a[3]); break;
			case 3: r = WorldGen.PlaceChest(a[0], a[1], (ushort)a[2], a[3] != 0, a[4]); break;
			case 4: WorldGen.PlaceChestDirect(a[0], a[1], (ushort)a[2], a[3], a[4]); break;
			case 5: r = Chest.Unlock(a[0], a[1]); break;
			case 6: r = Chest.Lock(a[0], a[1]); break;
			case 7: r = Chest.FindEmptyChest(a[0], a[1]); break;
			case 8: r = Chest.NearOtherChests(a[0], a[1]); break;
			case 9: r = Chest.AfterPlacement_Hook(a[0], a[1], a[2], a[3]); break;
			case 10: r = Chest.CreateChest(a[0], a[1], a[2]); break;
			case 11: r = Chest.CanDestroyChest(a[0], a[1]); break;
			case 12: r = Chest.DestroyChest(a[0], a[1]); break;
			case 13: Chest.DestroyChestDirect(a[0], a[1], a[2]); break;
			case 14: DD2Event.ClearAllDD2EnergyCrystalsInChests(); break;
			case 15: Projectile.UseGasTrapInChest(a[0], _trap, a[1], a[2], a[3]); break;
			case 16: Call(typeof(Wiring), "Extractinator", a[0], a[1]); break;
			case 17: { int t, k; ExtractinatorHelper.RollExtractinatorDrop(a[0], a[1], out t, out k); r = t + " x" + k; break; }
			case 18: Call(typeof(Wiring), "Hopper", a[0], a[1]); break;
			case 19: Minecart.HitTrackSwitch(new Vector2(a[0] + a[4] / 8f, a[1] + a[4] / 16f), a[2], a[3], new Minecart.Customization { MinecartTextureWidth = 50f + a[4], MagnetOffset = new Vector2(25f, 26f - a[4] / 2f) }); break;
			case 20: Minecart.FlipSwitchTrack(a[0], a[1]); break;
			}
			return r == null ? "" : r.ToString();
		}
		static void Put(StringBuilder sb, Chest c, string tag) { sb.Append(tag).Append(c.index).Append('@').Append(c.x).Append(',').Append(c.y).Append(c.name); foreach (Item it in c.item) if (it == null) sb.Append(" null"); else if (it.type != 0 || it.tag != 0) sb.Append(' ').Append(it); }
		static string Run(ulong seed, bool native, out int entry)
		{
			Make(seed); H.Native = native; entry = _entry; string ret;
			try { ret = Go1(); }
			catch (Exception e) { while (e is TargetInvocationException && e.InnerException != null) e = e.InnerException; ret = "threw " + e.GetType().Name; }
			var sb = new StringBuilder("entry " + entry + " (" + string.Join(",", _a) + ") net " + Main.netMode + " = " + ret + " | " + string.Join("; ", H.Trace.ToArray()) + " || best " + WorldGen.bestX + "," + WorldGen.bestY + " chest " + Main.player[2].chest);
			int full = 0; for (int i = 0; i < 8000; i++) if (Main.chest[i] != null) { full++; if (i < 20) Put(sb, Main.chest[i], " c"); } sb.Append(" chests ").Append(full).Append('/').Append(Chest.All.Count);
			int kh = 0; foreach (var kv in Chest.All) kh += kv.Key.X * 31 + kv.Key.Y * 7001 + kv.Value.index * 900007; sb.Append(" keys ").Append(kh);
			if (_trap != null) Put(sb, _trap, " trap ");
			if (entry == 1) foreach (NPC n in Main.npc) sb.Append(" n").Append(n.type).Append(n.homeless).Append(n.netUpdate).Append(n.homeTileX).Append(',').Append(n.homeTileY).Append(',').Append(n.direction);
			if (entry == 18) for (int i = 0; i < 30; i++) sb.Append(" w").Append(Main.item[i].inner);
			ulong h = 1469598103934665603UL;
			if (entry != 1) for (int x = X - 32; x < X + 32; x++) for (int y = Y - 14; y < Y + 21; y++) { Tile t = Main.tile[x, y < Y + 14 ? y : y + 119]; h = (h ^ (t == null ? 99UL : (ulong)t.type | (t.act ? 1UL << 16 : 0) | (t.half ? 1UL << 52 : 0) | (ulong)(ushort)t.frameX << 17 | (ulong)(ushort)t.frameY << 34)) * 1099511628211UL; }
			return sb.Append(" tiles ").Append(h).ToString();
		}
		public static int Go(string[] args)
		{
			Minecart.SetTypes();
			foreach (int i in new[] { 1, 2, 3, 19, 26, 138, 0 }) Main.tileSolid[i] = i != 26; Main.tileSolidTop[19] = true; Main.tileSolidTop[14] = true; Main.tileSolid[21] = false;
			TileID.Sets.Campfires[215] = TileID.Sets.Boulders[138] = TileID.Sets.BasicChest[21] = TileID.Sets.BasicChest[467] = true; ItemID.Sets.ItemsThatShouldNotBeInInventory[58] = true;
			for (int i = 0; i < 6000; i++) ItemID.Sets.ExtractinatorMode[i] = i % 9 - 1; for (int i = 71; i < 75; i++) { var it = new Item(); it.SetDefaults(i); ContentSamples.ItemsByType[i] = it; }
			if (!ChestUseBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			int rounds = args.Length > 0 ? int.Parse(args[0]) : 40000; if (args.Length > 1) { _s ^= ulong.Parse(args[1]) * 0x9E3779B97F4A7C15UL; R(); }
			if (args.Length > 2) _entries = new[] { int.Parse(args[2]) };
			long bad = 0, threw = 0; var did = new SortedDictionary<int, int>();
			for (int i = 0; i < rounds; i++)
			{
				if (i % 1000 == 0) Terrain();
				ulong seed = R(); int e; string a = Run(seed, false, out e), b = Run(seed, true, out e);
				if (a.Contains("= threw ")) threw++; int n; did.TryGetValue(e, out n); did[e] = n + 1;
				if (a != b && bad++ < 5) Console.WriteLine("MISMATCH round " + i + "\n  managed " + a + "\n  native  " + b);
			}
			var sb = new StringBuilder("cases by entry:"); foreach (var kv in did) sb.Append(" " + kv.Key + ":" + kv.Value); Console.WriteLine(sb);
			sb = new StringBuilder("effects:"); foreach (var kv in H.Seen) sb.Append(" " + kv.Key + ":" + kv.Value); Console.WriteLine(sb);
			Console.WriteLine(ChestUseBridge.Report() + ", managed throws " + threw);
			Console.WriteLine("DONE cases " + rounds + " mismatches " + bad);
			return bad == 0 ? 0 : 1;
		}
	}
	public static class EntryPoint { public static int Main(string[] a) { return Program.Go(a); } }
}
