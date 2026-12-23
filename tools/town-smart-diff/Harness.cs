// Plan 72, 10b-12c and 10b-5: differential harness for `town_rooms` and `smart_interact`. tools/town-smart-diff.sh compiles the pristine TownRoomManager and
// smart interact system, pastes the pristine helpers into the stubs, adds the hooked TownRoomManager of server/ under another name and the real bridges.
// It runs on the game's Mono with the real FNA.dll. Rooms: the same random calls on both managers, comparing each result, exception, saved bytes and dusts.
// Smart interact: a random world, player, pointer, NPCs and projectiles; the pristine lookup and the bridge, comparing every static either one writes.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.ObjectInteractions;
using Terraria.GameInput;
using Terraria.ID;
using Terraria.PortDiag;
using Terraria.UI.Gamepad;

namespace Terraria.PortDiag
{
	internal static class PortDiagEnv { public static readonly bool RustLive = true; }
	internal static class TileGridBridge { public static readonly bool On = false; public static void EnsureForReader() { } }
}
namespace Terraria.UI.Gamepad { public static class UILinkPointNavigator { public static bool InUse; } }
namespace Terraria.GameInput { public static class PlayerInput { public static bool UsingGamepad; public static class SettingsForUI { public static bool ShowGamepadHints; } } }
namespace Terraria.ID
{
	public static class NPCID { public static readonly int Count = 697; }
	public static class TileID
	{
		public static readonly int Count = 760;
		public static class Sets { public static bool[] Campfires = new bool[760], CountsAsWaterForCrafting = new bool[760], DisableSmartInteract = new bool[760]; }
	}
	public static class ContentSamples { public static Dictionary<int, NPC> NpcsByNetId = new Dictionary<int, NPC>(); }
}
namespace Terraria
{
	public class Tile { public ushort type; public short frameX, frameY; public bool act; public bool active() { return act; } }
	public class Item { public int type, stack; public bool IsAir { get { return type <= 0 || stack <= 0; } } }
	public class Entity
	{
		public bool active; public Vector2 position; public int width, height;
		public Rectangle Hitbox { get { return new Rectangle((int)position.X, (int)position.Y, width, height); } }
		public Vector2 Center { get { return new Vector2(position.X + (float)(width / 2), position.Y + (float)(height / 2)); } }
		public Vector2 Bottom { get { return new Vector2(position.X + (float)(width / 2), position.Y + (float)height); } }
	}
	public class NPC : Entity { public bool townNPC, homeless; public int type, housingCategory; }
	public class Projectile : Entity { }
	public static class Recipe { public static bool[] TileUsedInRecipes = new bool[760]; }
	public static class Dust { public static List<string> Log = new List<string>(); public static void QuickDust(Point p, Color c) { Log.Add(p.X + "," + p.Y + " " + c.PackedValue); } }
	public static class WorldGen
	{
#include_worldgen
	}
	public static class Collision
	{
#include_collision
	}
	public static class Utils
	{
#include_utils
	}
	public class Player : Entity
	{
		public static int tileRangeX, tileRangeY, tileTargetX, tileTargetY;
		public float gravDir = 1f; public Vector2? PotionOfReturnHomePosition; public Item[] inventory = new Item[59];
		public List<int> _projectilesToInteractWith = new List<int>(); private SmartInteractSystem _smartInteractSys = new SmartInteractSystem();
#include_player
	}
	public static class Main
	{
		public static int maxTilesX = W, maxTilesY = Hh, maxNPCs = 24, myPlayer, netMode, sundialCooldown, moondialCooldown, screenHeight = 600; public const int W = 110, Hh = 90;
		public static Tile[,] tile = new Tile[W, Hh]; public static NPC[] npc = new NPC[24]; public static Projectile[] projectile = new Projectile[10]; public static Player[] player = { new Player() };
		public static Item mouseItem = new Item(); public static Vector2 MouseScreen, screenPosition;
		public static bool SmartCursorIsUsed, HoveringOverAnNPC, fastForwardTimeToDawn, fastForwardTimeToDusk;
		public static bool SmartInteractShowingGenuine, SmartInteractShowingFake, SmartInteractPotionOfReturn;
		public static int SmartInteractNPC, SmartInteractProj, SmartInteractX, SmartInteractY, TileInteractionLX, TileInteractionLY, TileInteractionHX, TileInteractionHY;
		public static List<Point> SmartInteractTileCoords = new List<Point>(), SmartInteractTileCoordsSelected = new List<Point>();
		public static Color hslToRgb(float a, float b, float c) { return new Color(a, b, c); }
#include_main
	}
	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }
		static float F(float a, float b) { return a + (b - a) * (N(1 << 20) / (float)(1 << 20)); }
		static readonly int[] Kinds = {
#include_kinds
		};
		static string Try(Func<string> f) { try { return f(); } catch (Exception e) { return "threw " + e.GetType().Name; } }

		// ---- rooms
		static int _roomBad; static SortedDictionary<int, int> _ops = new SortedDictionary<int, int>();
		static string RoomOp(int op, dynamic_ m, int t, int x, int y, bool f, byte[] file)
		{
			Dust.Log.Clear();
			string r = Try(() =>
			{
				switch (op)
				{
				case 0: { Point p; bool b = m.HasRoom(t, out p); return b + " " + p.X + "," + p.Y; }
				case 1: return m.HasRoomQuick(t).ToString();
				case 2: m.SetRoom(t, x, y); return "";
				case 3: m.SetRoom(t, new Point(x, y)); return "";
				case 4: m.KickOut(new NPC { type = t }); return "";
				case 5: m.KickOut(t); return "";
				case 6: { var l = new List<int> { -7 }; m.AddOccupantsToList(x, y, l); return string.Join(",", l); }
				case 7: return m.GetHouseholdStatus(new NPC { type = t, homeless = f }).ToString();
				case 8: m.DisplayRooms(); return string.Join(";", Dust.Log);
				case 9: m.Clear(); return "";
				case 10: m.Load(new BinaryReader(new MemoryStream(file))); return "";
				case 11: return m.CanNPCsLiveWithEachOther(new NPC { housingCategory = x % 3 }, new NPC { housingCategory = y % 3 }).ToString();
				}
				return "";
			});
			var s = new MemoryStream(); m.Save(new BinaryWriter(s));
			return r + " | " + BitConverter.ToString(s.ToArray());
		}
		static void Rooms(int rounds)
		{
			var a = new Old(); var b = new New();
			for (int i = 0; i < rounds; i++)
			{
				int op = N(40) == 0 ? 9 : N(30) == 0 ? 10 : N(12); if (op >= 9 && op <= 10 && N(3) != 0) op = 2;
				int t = N(60) == 0 ? N(2) == 0 ? -1 : 697 : N(3) == 0 ? N(697) : 17 + N(8), x = 40 + N(4), y = 50 + N(4); bool f = N(2) == 0;
				var ms = new MemoryStream(); var w = new BinaryWriter(ms); int n = N(5); w.Write(n);
				for (int k = 0; k < n; k++) { w.Write(17 + N(8)); w.Write(40 + N(4)); w.Write(50 + N(4)); }
				string p = RoomOp(op, a, t, x, y, f, ms.ToArray()), q = RoomOp(op, b, t, x, y, f, ms.ToArray());
				int c; _ops.TryGetValue(op, out c); _ops[op] = c + 1;
				if (p != q && _roomBad++ < 5) Console.WriteLine("MISMATCH rooms " + i + " op " + op + " t " + t + "\n  managed " + p + "\n  native  " + q);
			}
		}
		public abstract class dynamic_
		{
			public abstract bool HasRoom(int t, out Point p); public abstract bool HasRoomQuick(int t); public abstract void SetRoom(int t, int x, int y); public abstract void SetRoom(int t, Point p);
			public abstract void KickOut(NPC n); public abstract void KickOut(int t); public abstract void AddOccupantsToList(int x, int y, List<int> l); public abstract byte GetHouseholdStatus(NPC n);
			public abstract void DisplayRooms(); public abstract void Clear(); public abstract void Load(BinaryReader r); public abstract void Save(BinaryWriter w); public abstract bool CanNPCsLiveWithEachOther(NPC a, NPC b);
		}
#include_wrappers

		// ---- smart interact
		static void Terrain()
		{
			int density = 2 + N(12);
			for (int x = 0; x < Main.W; x++) for (int y = 0; y < Main.Hh; y++) Main.tile[x, y] = new Tile { act = N(12) == 0, type = (ushort)N(760), frameX = (short)(18 * N(8)), frameY = (short)(18 * N(8)) };
			for (int k = 0; k < Main.W * Main.Hh / (density * 4); k++)
			{
				// Objects of consistent frames, so the footprints line up as in a real world.
				int ty = Kinds[N(Kinds.Length)], w = 1 + N(4), h = 1 + N(4), x0 = N(Main.W), y0 = N(Main.Hh), st = N(3);
				for (int x = 0; x < w; x++) for (int y = 0; y < h; y++) if (x0 + x < Main.W && y0 + y < Main.Hh)
					{ Tile t = Main.tile[x0 + x, y0 + y]; t.act = N(20) != 0; t.type = (ushort)ty; t.frameX = (short)(18 * (x + st * w)); t.frameY = (short)(18 * y + N(30) / 29 * N(20)); }
			}
			if (N(3) == 0) for (int k = 0; k < 200; k++) Main.tile[N(Main.W), N(Main.Hh)] = null;
			var flat = new int[Main.W * Main.Hh * 4];
			for (int x = 0; x < Main.W; x++) for (int y = 0; y < Main.Hh; y++) { Tile t = Main.tile[x, y]; if (t == null) continue; int i = 4 * (x * Main.Hh + y); flat[i] = t.type; flat[i + 1] = t.act ? 1 : 0; flat[i + 2] = t.frameX; flat[i + 3] = t.frameY; }
			SmartInteractBridge.TestTiles = flat;
		}
		static T Put<T>(T e, Vector2 near, float d) where T : Entity { e.active = N(6) != 0; e.width = 8 + N(40); e.height = 8 + N(50); e.position = near + new Vector2(F(-d, d), F(-d, d)); return e; }
		static void Scene()
		{
			Player p = Main.player[0]; p.width = 20; p.height = N(5) == 0 ? 28 : 42; bool edge = N(12) == 0;
			p.position = new Vector2(F(edge ? 0 : 500, edge ? 1750 : 1200), F(edge ? 0 : 450, edge ? 1430 : 950)); if (N(3) == 0) p.position = new Vector2((int)p.position.X / 16 * 16, (int)p.position.Y / 16 * 16);
			p.gravDir = N(6) == 0 ? -1f : 1f; Player.tileRangeX = N(12) == 0 ? 30 : 3 + N(8); Player.tileRangeY = N(12) == 0 ? 25 : 2 + N(8);
			Main.screenPosition = new Vector2((int)p.position.X - 400, (int)p.position.Y - 300); float r = N(3) == 0 ? 500 : 120;
			Main.MouseScreen = new Vector2((int)F(400 - r, 400 + r), (int)F(300 - r, 300 + r));
			Vector2 m = Main.ReverseGravitySupport(Main.MouseScreen) + Main.screenPosition;
			Player.tileTargetX = (int)(m.X / 16f); Player.tileTargetY = (int)(m.Y / 16f);
			Main.SmartCursorIsUsed = N(3) != 0; PlayerInput.SettingsForUI.ShowGamepadHints = N(3) == 0; PlayerInput.UsingGamepad = N(4) == 0; Main.HoveringOverAnNPC = N(3) == 0; UILinkPointNavigator.InUse = N(12) == 0;
			Main.mouseItem = new Item { type = N(15) == 0 ? 5 : 0, stack = 1 };
			p.PotionOfReturnHomePosition = N(4) == 0 ? (Vector2?)(p.position + new Vector2(F(-200, 200), F(-200, 200))) : null;
			for (int i = 0; i < 59; i++) p.inventory[i] = new Item(); if (N(2) == 0) p.inventory[N(59)] = new Item { type = 1293, stack = N(4) }; if (N(2) == 0) p.inventory[N(59)] = new Item { type = 949, stack = N(4) };
			Main.netMode = N(3); Main.sundialCooldown = N(2); Main.moondialCooldown = N(2); Main.fastForwardTimeToDawn = N(4) == 0; Main.fastForwardTimeToDusk = N(4) == 0;
			bool npcs = N(2) == 0; for (int i = 0; i < 24; i++) { Main.npc[i] = Put(new NPC { townNPC = N(3) != 0 }, N(4) == 0 ? m : p.position, 300); if (!npcs) Main.npc[i].active = false; }
			if (N(3) == 0) { NPC a = Main.npc[N(12)], b = Main.npc[12 + N(12)]; b.position = a.position; b.width = a.width; b.height = a.height; }
			p._projectilesToInteractWith.Clear(); for (int i = 0; i < 10; i++) { Main.projectile[i] = Put(new Projectile(), N(4) == 0 ? m : p.position, 200); if (N(12) == 0) p._projectilesToInteractWith.Add(N(10)); }
			for (int i = 0; i < p._projectilesToInteractWith.Count; i++) if (Main.projectile[p._projectilesToInteractWith[i]] == null) p._projectilesToInteractWith[i] = 0;
		}
		static string State()
		{
			var sb = new StringBuilder(); foreach (int v in new[] { Main.SmartInteractNPC, Main.SmartInteractProj, Main.SmartInteractX, Main.SmartInteractY, Main.TileInteractionLX, Main.TileInteractionLY, Main.TileInteractionHX, Main.TileInteractionHY }) sb.Append(v).Append(' ');
			sb.Append(Main.SmartInteractShowingGenuine).Append(Main.SmartInteractShowingFake).Append(Main.SmartInteractPotionOfReturn).Append(" C");
			foreach (Point p in Main.SmartInteractTileCoords) sb.Append(p.X).Append(',').Append(p.Y).Append(' '); sb.Append('S'); foreach (Point p in Main.SmartInteractTileCoordsSelected) sb.Append(p.X).Append(',').Append(p.Y).Append(' ');
			return sb.ToString();
		}
		static void Junk() { Main.SmartInteractNPC = Main.SmartInteractProj = Main.SmartInteractX = Main.TileInteractionLX = 77; Main.SmartInteractShowingFake = Main.SmartInteractShowingGenuine = true; Main.SmartInteractTileCoords.Add(new Point(1, 1)); Main.SmartInteractTileCoordsSelected.Add(new Point(2, 2)); }
		static int Go(string[] args)
		{
			int rounds = args.Length > 0 ? int.Parse(args[0]) : 100000; if (args.Length > 1) { _s ^= ulong.Parse(args[1]) * 0x9E3779B97F4A7C15UL; R(); }
			foreach (int i in new[] { 215 }) TileID.Sets.Campfires[i] = true; foreach (int i in new[] { 172, 207 }) TileID.Sets.CountsAsWaterForCrafting[i] = true;
			foreach (int i in new[] { 4, 410, 480, 509, 657, 658, 720, 721, 725, 733, 395, 698, 334, 33, 455, 471, 520 }) TileID.Sets.DisableSmartInteract[i] = true;
			foreach (int i in new[] { 13, 16, 17, 18, 26, 77, 86, 94, 96, 101, 106, 114, 134, 172, 215, 243, 283, 412 }) Recipe.TileUsedInRecipes[i] = true;
			if (!TownRoomsBridge.Live) { Console.WriteLine("native rooms not live"); return 2; }
			Rooms(rounds);
			int bad = 0; var seen = new SortedDictionary<string, int>();
			for (int i = 0; i < rounds; i++)
			{
				if (i % 200 == 0) Terrain();
				Scene(); if (i == 0 && !SmartInteractBridge.Live) { Console.WriteLine("native interact not live"); return 2; }
				Player p = Main.player[0];
				Junk(); string a = Try(() => { p.SmartInteractLookup(); return State(); });
				Junk(); string b = Try(() => SmartInteractBridge.Run(p) ? State() : "failed");
				string k = a.StartsWith("threw") ? a : Main.SmartInteractPotionOfReturn ? "potion" : Main.SmartInteractProj != -1 ? "projectile" : Main.SmartInteractNPC != -1 ? "npc" : Main.SmartInteractShowingFake ? "fake" : Main.SmartInteractX != -1 ? "tile" : Main.SmartInteractTileCoords.Count > 0 ? "coords only" : "none";
				int n; seen.TryGetValue(k, out n); seen[k] = n + 1;
				if (a != b && bad++ < 5) Console.WriteLine("MISMATCH interact " + i + "\n  managed " + a + "\n  native  " + b);
			}
			var sb = new StringBuilder("room calls:"); foreach (var kv in _ops) sb.Append(" " + kv.Key + ":" + kv.Value); Console.WriteLine(sb);
			sb = new StringBuilder("interact results:"); foreach (var kv in seen) sb.Append(" " + kv.Key + ":" + kv.Value); Console.WriteLine(sb);
			Console.WriteLine("DONE cases " + rounds + " rooms, " + rounds + " interact; mismatches " + _roomBad + " rooms, " + bad + " interact");
			return bad + _roomBad == 0 ? 0 : 1;
		}
		public static int Main_(string[] a) { return Go(a); }
	}
	public static class EntryPoint { public static int Main(string[] a) { return Program.Main_(a); } }
}
