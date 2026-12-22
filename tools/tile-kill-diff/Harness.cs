using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Tile_Entities;
using Terraria.Enums;
using Terraria.ID;
using Terraria.ObjectData;
using M = Terraria.Main;

namespace Microsoft.Xna.Framework
{
	public struct Vector2 { public float X, Y; public Vector2(float x, float y) { X = x; Y = y; } }
	public struct Point { public int X, Y; public Point(int x, int y) { X = x; Y = y; } }
}
namespace Terraria.Localization { public class NetworkText { } }
namespace Terraria.GameContent { public static class FixExploitManEaters { public static bool SpotProtected(int x, int y) { Terraria.Program.Log("SpotProtected(" + x + "," + y + ")"); return (x + y * 5 + Terraria.Program.Salt) % 29 == 0; } } }
namespace Terraria.GameContent.Achievements { public static class AchievementsHelper { public static void NotifyTileDestroyed(Terraria.Player player, ushort tile) { Terraria.Program.Log("Notify(" + player.whoAmI + "," + tile + ")"); } } }
namespace Terraria.GameContent.Tile_Entities
{
	public class TEItemFrame : Terraria.DataStructures.TileEntityType<TEItemFrame> { public Terraria.Item item = new Terraria.Item(); public void DropItem() { Terraria.Program.Log("TEDrop(ItemFrame," + Position + ")"); } }
	public class TEDeadCellsDisplayJar : Terraria.DataStructures.TileEntityType<TEDeadCellsDisplayJar> { public Terraria.Item item = new Terraria.Item(); public void DropItem() { Terraria.Program.Log("TEDrop(Jar," + Position + ")"); } }
	public class TEWeaponsRack : Terraria.DataStructures.TileEntityType<TEWeaponsRack> { public Terraria.Item item = new Terraria.Item(); public void DropItem() { Terraria.Program.Log("TEDrop(Rack," + Position + ")"); } }
	public class TEFoodPlatter : Terraria.DataStructures.TileEntityType<TEFoodPlatter> { public Terraria.Item item = new Terraria.Item(); public void DropItem() { Terraria.Program.Log("TEDrop(Platter," + Position + ")"); } }
	public class TELogicSensor : Terraria.DataStructures.TileEntityType<TELogicSensor> { }
	public abstract class TELeashedEntityAnchorWithItem : Terraria.DataStructures.TileEntity { public void DropItemForTileBreak() { Terraria.Program.Log("LeashDrop(" + Position + ")"); } }
	public class TEKiteAnchor : TELeashedEntityAnchorWithItem { public static void Kill(int x, int y) { Terraria.Program.Log("TEKill(Kite," + x + "," + y + ")"); } }
	public class TECritterAnchor : TELeashedEntityAnchorWithItem { public static void Kill(int x, int y) { Terraria.Program.Log("TEKill(Critter," + x + "," + y + ")"); } }
}
namespace Terraria.DataStructures
{
	public interface IEntitySource { }
	public class EntitySource_TileBreak : IEntitySource { public int X, Y; }
	public abstract class TileEntity
	{
		public string Position = "";
		public static Dictionary<(int, int), TileEntity> ByPosition = new Dictionary<(int, int), TileEntity>();
		public static bool TryGetAt<T>(int x, int y, out T result) where T : TileEntity
		{
			Terraria.Program.Log("TryGetAt(" + typeof(T).Name + "," + x + "," + y + ")");
			result = null;
			if (ByPosition.TryGetValue((x, y), out TileEntity e) && e is T t) { result = t; return true; }
			return false;
		}
	}
	public abstract class TileEntityType<T> : TileEntity where T : TileEntity { public static void Kill(int x, int y) { Terraria.Program.Log("TEKill(" + typeof(T).Name + "," + x + "," + y + ")"); } }
	[Flags] public enum TileDataType { Tile = 1, TilePaint = 2, Liquid = 4, Slope = 8, Wiring = 16, Actuator = 32, Wall = 64, WallPaint = 128 }
}
namespace Terraria.Enums { public enum LiquidPlacement { Allowed, NotAllowed, OnlyInFullLiquid, OnlyInLiquid } }
namespace Terraria.ObjectData
{
	public class TileObjectData
	{
		public LiquidPlacement WaterPlacement;
		public static TileObjectData GetTileData(int type, int style)
		{
			Terraria.Program.Log("GetTileData(" + type + "," + style + ")");
			if ((type + style) % 5 == 0) return null;
			return new TileObjectData { WaterPlacement = (LiquidPlacement)((type * 3 + style) % 4) };
		}
	}
}
namespace Terraria.Audio
{
	public class LegacySoundStyle { public string Name; public LegacySoundStyle(string n) { Name = n; } }
	public static class SoundEngine
	{
		public static object PlaySound(LegacySoundStyle type, int x = -1, int y = -1, float pitchOffset = 0f, float volumeScale = 1f) { Terraria.Program.Log("Sound(" + type.Name + "," + x + "," + y + ")"); return null; }
		public static object PlaySound(int type, int x = -1, int y = -1, int Style = 1, float volumeScale = 1f, float pitchOffset = 0f) { Terraria.Program.Log("Sound(" + type + "," + x + "," + y + "," + Style + ")"); return null; }
	}
}
namespace Terraria.ID
{
	public static class SoundID
	{
		public static readonly LegacySoundStyle Item27 = new LegacySoundStyle("Item27"), Item30 = new LegacySoundStyle("Item30"), Item48 = new LegacySoundStyle("Item48"), Item49 = new LegacySoundStyle("Item49"),
			Item50 = new LegacySoundStyle("Item50"), Item52 = new LegacySoundStyle("Item52"), Item127 = new LegacySoundStyle("Item127"), Item173 = new LegacySoundStyle("Item173"), Item177 = new LegacySoundStyle("Item177"), NPCHit25 = new LegacySoundStyle("NPCHit25");
	}
	public static class TileID
	{
		public static readonly ushort Count = 754;
		public static class Sets
		{
			public static bool[] IsShakeable = Mk(5, 1, 6), Ices = Mk(161, 3, 9), Boulders = Mk(138, 2, 10);
			public static bool[] IsADripTile = Mk(5, 7, 4), Torches = Mk(4, 13, 93), ResetsHalfBrickPlacementAttempt = Mk(3, 5, 8), BreakableWhenPlacing = Mk(2, 6, 9), NotReallySolid = Mk(7, 9, 5), IsBeam = Mk(11, 7, 3), Platforms = Mk(19, 3, 5),
				tileMossBrick = Mk(13, 5, 7), BasicChest = Mk(21, 6, 11), TruncatesWalls = Mk(17, 4, 6), IsATreeTrunk = Mk(5, 3, 9), PreventsTileReplaceIfOnTopOfIt = Mk(7, 2, 8);
			static bool[] Mk(int a, int b, int c) { var r = new bool[800]; for (int i = 0; i < 800; i++) r[i] = (i * a + b) % (c + 7) < 2 || i == a || i == a * 3; return r; }
		}
	}
	public static class WallID
	{
		public static readonly ushort Count = 367;
		public static class Sets { public static bool[] AllowsPlantsToGrow = Mk(); static bool[] Mk() { var r = new bool[400]; for (int i = 0; i < 400; i++) r[i] = i % 3 != 1; return r; } }
	}
}
namespace Terraria.GameContent { public static class SpecialSeedFeatures { public static bool RainbowSandAndBlackSandWalls; } }
namespace Terraria.PortDiag { internal static class PortDiagEnv { public static readonly bool RustLive = true; } }

namespace Terraria
{
	public class Player { public int direction = 1; public int whoAmI; public void InterruptItemUsageIfOverTile(int tileTypeToBeOver) { Program.Log("Interrupt(" + whoAmI + "," + tileTypeToBeOver + ")"); } }
	public static class Collision { public static bool EmptyTile(int i, int j, bool ignoreTiles = false) { return ((i * 5 + j * 3) & 3) == 0; } }
	public static class Minecart { public static void PlaceTrack(Tile t, int style) { Program.Log("PlaceTrack(" + t.type + "," + style + ")"); } }
	public static class Dust { public static int NewDust(Vector2 p, int w, int h, int type, float sx = 0f, float sy = 0f, int alpha = 0, object c = null, float scale = 1f) { Program.Log("NewDust(" + p.X + "," + p.Y + "," + type + ")"); return 1; } }
	public class Tile
	{
		public ushort type, wall; public short frameX, frameY; public byte liquid, slp, col, lt, fnum; public bool act, half, checking, inact, paintCleared;
		public bool w1, w2, w3, w4, act2;
		public bool wire() => w1; public void wire(bool wire) { w1 = wire; }
		public bool wire2() => w2; public void wire2(bool wire2) { w2 = wire2; }
		public bool wire3() => w3; public void wire3(bool wire3) { w3 = wire3; }
		public bool wire4() => w4; public void wire4(bool wire4) { w4 = wire4; }
		public bool actuator() => act2; public void actuator(bool actuator) { act2 = actuator; }
		public bool inActive() => inact;
		public void lava(bool lava) { if (lava) lt = 1; else if (lt == 1) lt = 0; }
		public void liquidType(int liquidType) { lt = (byte)liquidType; }
		public void inActive(bool inActive) { inact = inActive; }
		public void frameNumber(byte frameNumber) { fnum = frameNumber; }
		public void ClearBlockPaintAndCoating() { col = 0; paintCleared = true; }
		public bool active() => act;
		public void active(bool active) { act = active; }
		public bool nactive() => act;
		public bool halfBrick() => half;
		public void halfBrick(bool halfBrick) { half = halfBrick; }
		public byte slope() => slp;
		public void slope(byte s) { slp = s; }
		public bool bottomSlope() => slp == 3 || slp == 4;
		public bool topSlope() => slp == 1 || slp == 2;
		public int blockType() { if (half) return 1; int n = slp; if (n > 0) n++; return n; }
		public bool checkingLiquid() => checking;
		public void color(byte c) { col = c; }
		public void Clear(TileDataType t)
		{
			if ((t & TileDataType.Tile) != 0) { type = 0; act = false; frameX = 0; frameY = 0; }
			if ((t & TileDataType.TilePaint) != 0) col = 0;
			if ((t & TileDataType.Slope) != 0) { slp = 0; half = false; }
		}
		public string Dump() => type + "/" + wall + "/" + frameX + "/" + frameY + "/" + liquid + "/" + slp + "/" + col + "/" + act + "/" + half + "/" + checking + "/" + lt + "/" + fnum + "/" + inact + "/" + paintCleared + "/" + w1 + w2 + w3 + w4 + act2;
	}
	public class UnifiedRandom
	{
		public int Mode; public ulong State; public List<string> Draws = new List<string>();
		public UnifiedRandom(int mode, ulong seed) { Mode = mode; State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		private int Pick(int lo, int hi)
		{
			int v;
			if (Mode == 0) v = lo; else if (Mode == 1) v = hi - 1;
			else { State = State * 6364136223846793005UL + 1442695040888963407UL; v = lo + (int)((State >> 33) % (ulong)(hi - lo)); }
			Draws.Add(lo + "," + hi + "=" + v);
			return v;
		}
		public int Next(int max) => Pick(0, max);
		public int Next(int min, int max) => Pick(min, max);
	}
	public static class RandExt { public static T NextFromList<T>(this UnifiedRandom random, params T[] objs) { return objs[random.Next(objs.Length)]; } }
	public static class Main
	{
		public static int maxTilesX = 4200, maxTilesY = 1200;
		public static double rockLayer = 700, worldSurface = 500;
		public static bool remixWorld, notTheBeesWorld, dontStarveWorld, tenthAnniversaryWorld, dedServ, gameMenu, getGoodWorld, drunkWorld;
		public static int netMode, myPlayer;
		public static int UnderworldLayer => maxTilesY - 200;
		public static Player LocalPlayer => player[myPlayer];
		public static Projectile[] projectile = new Projectile[1001];
		public static Tile[,] tile = new Tile[4300, 1300];
		public static bool[] tileNoAttach = new bool[800], tileTable = new bool[800], tileSolid = new bool[800], tileCut = new bool[800], tileFrameImportant = new bool[800], tileSolidTop = new bool[800], tileMoss = new bool[800], tileAlch = new bool[800];
		public static Player[] player = { new Player { direction = 1, whoAmI = 0 }, new Player { direction = -1, whoAmI = 1 } };
		public static UnifiedRandom rand;
		static Main()
		{
			for (int t = 0; t < 800; t++) { tileSolid[t] = t % 5 != 4; tileCut[t] = t % 7 == 3; tileFrameImportant[t] = t % 4 == 1; tileSolidTop[t] = t % 11 == 2; }
			foreach (int t in new[] { 179, 381, 534, 536, 539, 625, 627, 180, 181, 182, 183 }) tileMoss[t] = true;
			foreach (int t in new[] { 82, 83, 84 }) tileAlch[t] = true;
		}
	}
	public static partial class WorldGen
	{
		public static UnifiedRandom genRand => Main.rand;
		public static volatile bool isGeneratingOrLoadingWorld;
		public static bool remixWorldGen;
#include_helpers
#include_method
#include_killtile
#include_cankill
		public enum SpecialKillTileContext { None, MowingTheGrass }
		public static bool CheckBoulderChest(int i, int j) { Program.Log("BoulderChest(" + i + "," + j + ")"); return (i * j + Program.Salt) % 4 == 0; }
		public static bool IsLockedDoor(Tile t) { Program.Log("LockedDoor(" + t.frameY + ")"); return t.frameY >= 594 || t.frameY % 54 == 0; }
		private static bool CheckTileBreakability_HasReasonToReturnEarly(int ignoreType, Tile target, bool scanForContainer) { Program.Log("ReasonEarly(" + ignoreType + "," + target.type + "," + scanForContainer + ")"); return target.type % 5 == 0; }
		private static bool stopDrops;
		public static bool StopDrops { set { stopDrops = value; } }
		public static int CheckTileBreakability(int x, int y) { Program.Log("Breakability(" + x + "," + y + ")"); int h = (x * 7 + y * 13 + Program.Salt) % 23; return h == 0 ? 1 : h == 1 ? 2 : 0; }
		public static bool CheckTileBreakability2_ShouldTileSurvive(int x, int y) { Program.Log("Survive(" + x + "," + y + ")"); return (x * 3 + y + Program.Salt) % 11 == 0; }
		public static int KillTile_GetTileDustAmount(bool fail, Tile tileCache) { Program.Log("DustAmount(" + fail + "," + tileCache.type + ")"); return fail ? 1 : tileCache.type % 3; }
		public static int KillTile_MakeTileDust(int i, int j, Tile tileCache) { Program.Log("MakeDust(" + i + "," + j + "," + tileCache.type + ")"); Main.rand.Next(5); return 6000; }
		private static void AttemptFossilShattering(int i, int j, Tile tileCache, bool fail) { Program.Log("Fossil(" + i + "," + j + "," + tileCache.type + "," + fail + ")"); if (tileCache.type == 404) Main.rand.Next(3); }
		private static void ShakeTree(int i, int j) { Program.Log("ShakeTree(" + i + "," + j + ")"); Main.rand.Next(4); }
		private static void KillTile_DropBait(int i, int j, Tile tileCache) { Program.Log("DropBait(" + i + "," + j + "," + tileCache.type + ")"); }
		public static void KillTile_DropItems(int x, int y, Tile tileCache, bool includeLargeObjectDrops = false) { Program.Log("DropItems(" + x + "," + y + "," + tileCache.type + "," + tileCache.frameX + ")"); Main.rand.Next(7); }
		public static void CheckExploitDestroyQueue() { Program.Log("DestroyQueue"); }
		public static IEntitySource GetItemSource_FromTileBreak(int x, int y) { return new TileSrc { X = x, Y = y }; }
		private static EntitySource_TileBreak GetProjectileSource_TileBreak(int x, int y) { return new EntitySource_TileBreak { X = x, Y = y }; }
	}
	public class TileSrc : IEntitySource { public int X, Y; }
	public class Item
	{
		public int stack = 1, type;
		public static int[] headType = Arr(3), bodyType = Arr(5), legType = Arr(7);
		static int[] Arr(int k) { var r = new int[300]; for (int i = 0; i < 300; i++) r[i] = i * k + 1; return r; }
		public static int NewItem(IEntitySource source, int X, int Y, int Width, int Height, int Type, int Stack = 1, bool noBroadcast = false, int pfix = 0, bool noGrabDelay = false, bool reverseLookup = false)
		{ var s = (TileSrc)source; Program.Log("NewItem(" + s.X + "," + s.Y + "," + X + "," + Y + "," + Width + "," + Height + "," + Type + "," + Stack + "," + noBroadcast + "," + pfix + ")"); return 0; }
	}
	public class Projectile
	{
		public bool netUpdate; public int type;
		public static int NewProjectile(IEntitySource spawnSource, float X, float Y, float SpeedX, float SpeedY, int Type, int Damage, float KnockBack, int Owner = -1, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f)
		{
			var s = (EntitySource_TileBreak)spawnSource; int i = Program.NextProj++;
			Program.Log("NewProjectile(" + s.X + "," + s.Y + "," + X + "," + Y + "," + SpeedX + "," + SpeedY + "," + Type + "," + Damage + "," + KnockBack + "," + Owner + ")");
			Main.projectile[i] = new Projectile { type = Type }; return i;
		}
	}
	public static class NetMessage
	{
		public static bool TrySendData(int msgType, int remoteClient = -1, int ignoreClient = -1, Terraria.Localization.NetworkText text = null, int number = 0, float number2 = 0f, float number3 = 0f, float number4 = 0f, int number5 = 0, int number6 = 0, int number7 = 0)
		{ Program.Log("Send(" + msgType + "," + number + "," + number2 + "," + number3 + ")"); return true; }
	}
	public static class Wiring
	{
		public static void PokeLogicGate(int lampX, int lampY) { Program.Log("PokeLogicGate(" + lampX + "," + lampY + ")"); }
		private static void ReActive(int i, int j) { Program.Log("ReActive(" + i + "," + j + ")"); M.tile[i, j].inact = false; }
		private static void DeActive(int i, int j) { Program.Log("DeActive(" + i + "," + j + ")"); M.tile[i, j].inact = true; }
#include_actuate
	}
	public static class Chest { public static bool CanDestroyChest(int X, int Y) { Program.Log("CanDestroyChest(" + X + "," + Y + ")"); return (X + Y + Program.Salt) % 3 != 0; } }
}

namespace Terraria
{
	public static unsafe class Program
	{
		public static List<string> Events = new List<string>();
		public static int Salt, NextProj;
		public static void Log(string s) { Events.Add(s); }
		public static void Touch(int x, int y, int salt)
		{
			if (x < 0 || y < 0 || x >= 4300 || y >= 1300) return;
			if (M.tile[x, y] == null) M.tile[x, y] = new Tile();
			if (((x * 7 + y * 3 + salt) & 3) != 0) { M.tile[x, y].act = true; M.tile[x, y].type = (ushort)((x + salt) % 700); }
		}
		static ulong Hash(ulong a) { a ^= a >> 33; a *= 0xff51afd7ed558ccdUL; a ^= a >> 33; a *= 0xc4ceb9fe1a85ec53UL; a ^= a >> 33; return a; }
		static readonly int[] Interesting = { 323, 26, 72, 77, 88, 467, 488, 80, 10, 235, 21, 138, 0, 1, 2, 5, 23, 109, 199, 477, 492, 633, 60, 661, 662, 70, 179, 381, 57, 481, 482, 483, 51, 58, 230, 147, 224, 161, 200, 419, 128, 269, 334, 395, 698, 471, 520, 723, 724, 470, 475, 404, 38, 13, 17, 4 };
		static void BuildMap(int ci, int cj, ulong seed, int centerType)
		{
			for (int x = ci - 5; x <= ci + 5; x++) for (int y = cj - 5; y <= cj + 5; y++) if (x >= 0 && x < 4300 && y >= 0 && y < 1300) M.tile[x, y] = null;
			TileEntity.ByPosition.Clear();
			for (int x = ci - 4; x <= ci + 4; x++)
				for (int y = cj - 4; y <= cj + 4; y++)
				{
					if (x < 0 || x >= 4300 || y < 0 || y >= 1300) continue;
					ulong h = Hash(seed * 1000003UL + (ulong)(x * 131 + y * 7919 + 17));
					if (h % 19 == 0 && !(x == ci && y == cj)) continue;
					var t = new Tile();
					t.act = (h >> 8) % 4 != 0;
					t.type = (ushort)Interesting[(int)((h >> 24) % (ulong)Interesting.Length)];
					if (x == ci && y == cj) { t.type = (ushort)centerType; t.act = (h >> 8) % 9 != 0; }
					t.wall = (ushort)((h >> 32) % 3 == 0 ? 62 : (h >> 34) % 5 == 0 ? (int)((h >> 36) % 300) : 0);
					t.liquid = (byte)((h >> 44) % 6 == 0 ? 100 : 0);
					int big = (int)((h >> 40) % 4);
					t.frameX = (short)(big == 0 ? (int)((h >> 20) % 6) * 18 : big == 1 ? 100 * (1 + (int)((h >> 18) % 30)) + (int)((h >> 20) % 3) * 18 : big == 2 ? 5000 * (int)((h >> 18) % 5) + (int)((h >> 20) % 4) * 18 : 10000 + (int)((h >> 18) % 20000));
					t.frameY = (short)((h >> 22) % 4 * 18);
					t.half = (h >> 56) % 9 == 0;
					M.tile[x, y] = t;
					if ((h >> 60) % 3 == 0)
					{
						TileEntity e = ((h >> 12) % 6) switch { 0 => new Terraria.GameContent.Tile_Entities.TEItemFrame(), 1 => new Terraria.GameContent.Tile_Entities.TEDeadCellsDisplayJar(), 2 => new Terraria.GameContent.Tile_Entities.TEWeaponsRack(), 3 => new Terraria.GameContent.Tile_Entities.TEFoodPlatter(), 4 => new Terraria.GameContent.Tile_Entities.TEKiteAnchor(), _ => new Terraria.GameContent.Tile_Entities.TECritterAnchor() };
						e.Position = x + "," + y;
						var f = e.GetType().GetField("item"); if (f != null) ((Item)f.GetValue(e)).stack = (int)((h >> 14) % 3);
						TileEntity.ByPosition[(x, y)] = e;
					}
				}
		}
		static string Snap(int ci, int cj)
		{
			var sb = new StringBuilder();
			for (int x = ci - 5; x <= ci + 5; x++) for (int y = cj - 5; y <= cj + 5; y++) { if (x < 0 || x >= 4300 || y < 0 || y >= 1300) continue; var t = M.tile[x, y]; sb.Append(t == null ? "-" : t.Dump()).Append('|'); }
			for (int i = 0; i < NextProj; i++) sb.Append(" p").Append(i).Append(M.projectile[i].netUpdate);
			return sb.ToString();
		}
		static long cases, bad, threw;
		static string Run(bool native, int i, int j, bool fail, bool effectOnly, bool noItem, int mode, ulong seed, int mapSeed, int centerType, out bool vthrew)
		{
			vthrew = false;
			int ci = Math.Max(0, Math.Min(4290, i)), cj = Math.Max(0, Math.Min(1290, j));
			BuildMap(ci, cj, (ulong)mapSeed, centerType);
			Events.Clear(); NextProj = 0; M.rand = new UnifiedRandom(mode, seed);
			try
			{
				if (native) { if (!Terraria.PortDiag.TileKillBridge.TryKillTile(i, j, fail, effectOnly, noItem)) return "FALLBACK"; }
				else WorldGen.KillTile(i, j, fail, effectOnly, noItem);
			}
			catch (Exception e) { vthrew = true; while (e.InnerException != null) e = e.InnerException; return "THREW " + e.GetType().Name + " " + string.Join(";", Events); }
			return string.Join(";", Events) + " " + Snap(ci, cj) + " draws=" + string.Join(";", M.rand.Draws);
		}
		static void Check(int i, int j, bool fail, bool effectOnly, bool noItem, int mode, ulong seed, int map, int flags, int centerType)
		{
			cases++;
			Salt = map;
			M.getGoodWorld = (flags & 1) != 0; M.remixWorld = (flags & 2) != 0; M.drunkWorld = (flags & 4) != 0; M.dedServ = (flags & 8) != 0; M.gameMenu = (flags & 16) != 0;
			M.netMode = (flags >> 5) % 3; M.myPlayer = (flags >> 7) & 1; WorldGen.StopDrops = (flags & 256) != 0;
			string a = Run(false, i, j, fail, effectOnly, noItem, mode, seed, map, centerType, out bool vt);
			string b = Run(true, i, j, fail, effectOnly, noItem, mode, seed, map, centerType, out bool nt);
			if (vt) threw++;
			if (a != b)
			{
				bad++;
				if (bad <= 12) Console.WriteLine("MISMATCH KillTile i=" + i + " j=" + j + " fail=" + fail + " eff=" + effectOnly + " noItem=" + noItem + " mode=" + mode + " map=" + map + " flags=" + flags + " center=" + centerType + "\n  vanilla: " + (a.Length > 900 ? a.Substring(0, 900) : a) + "\n  native : " + (b.Length > 900 ? b.Substring(0, 900) : b));
			}
		}
		static int AboveType = -1, AboveFrameX;
		static string RunTool(bool native, int op, int i, int j, ulong seed, int map, int centerType, bool frames)
		{
			int ci = Math.Max(0, Math.Min(4290, i)), cj = Math.Max(0, Math.Min(1290, j));
			BuildMap(ci, cj, (ulong)map, centerType);
			if (AboveType >= 0) { M.tile[ci, cj] = new Tile { type = (ushort)centerType, act = true }; M.tile[ci, cj - 1] = new Tile { type = (ushort)AboveType, act = true, frameX = (short)AboveFrameX, frameY = (short)(AboveFrameX % 7 * 18) }; }
			for (int x = ci - 4; x <= ci + 4; x++) for (int y = cj - 4; y <= cj + 4; y++) { Tile t = (x >= 0 && y >= 0 && x < 4300 && y < 1300) ? M.tile[x, y] : null; if (t == null || AboveType >= 0) continue; ulong hh = Hash((ulong)(x * 31 + y) ^ seed); t.w1 = (hh & 1) != 0; t.w2 = (hh & 2) != 0; t.w3 = (hh & 4) != 0; t.w4 = (hh & 8) != 0; t.act2 = (hh & 16) != 0; t.inact = (hh & 32) != 0; if (frames) { t.frameX = (short)((hh >> 8) % 300); t.frameY = (short)((hh >> 16) % 700); } }
			Events.Clear(); NextProj = 0; M.rand = new UnifiedRandom(2, seed);
			string r;
			try
			{
				bool v; bool d = false;
				string[] names = { "PlaceWire", "PlaceWire2", "PlaceWire3", "PlaceWire4", "PlaceActuator", "KillWire", "KillWire2", "KillWire3", "KillWire4", "KillActuator" };
				if (op < 10)
				{
					int kind = op % 5; bool place = op < 5;
					if (native) { if (!Terraria.PortDiag.TileKillBridge.TryWireTool(kind, place, i, j, out v)) return "FALLBACK"; }
					else v = (bool)typeof(WorldGen).GetMethod(names[op]).Invoke(null, new object[] { i, j });
				}
				else if (op == 10) { if (native) { if (!Terraria.PortDiag.TileKillBridge.TryActuate(i, j, out v)) return "FALLBACK"; } else v = Wiring.Actuate(i, j); }
				else if (op == 11) { if (native) { if (!Terraria.PortDiag.TileKillBridge.TryCanKillTile(i, j, out v, out d)) return "FALLBACK"; } else v = WorldGen.CanKillTile(i, j, out d); }
				else { var ctx = op == 12 ? WorldGen.SpecialKillTileContext.MowingTheGrass : WorldGen.SpecialKillTileContext.None; if (native) { if (!Terraria.PortDiag.TileKillBridge.TryCanKillTileCtx(i, j, ctx, out v)) return "FALLBACK"; } else v = WorldGen.CanKillTile(i, j, ctx); }
				r = v + "/" + d;
			}
			catch (Exception e) { while (e.InnerException != null) e = e.InnerException; r = "THREW " + e.GetType().Name; }
			return r + " " + string.Join(";", Events) + " " + Snap(ci, cj) + " draws=" + string.Join(";", M.rand.Draws);
		}
		static void CheckTool(int op, int i, int j, ulong seed, int map, int flags, int centerType, bool frames)
		{
			cases++;
			Salt = map; M.netMode = (flags >> 5) % 3;
			string a = RunTool(false, op, i, j, seed, map, centerType, frames), b = RunTool(true, op, i, j, seed, map, centerType, frames);
			if (a.StartsWith("THREW")) threw++;
			if (a != b)
			{
				bad++;
				if (bad <= 12) Console.WriteLine("MISMATCH tool op=" + op + " i=" + i + " j=" + j + " center=" + centerType + " map=" + map + "\n  vanilla: " + (a.Length > 700 ? a.Substring(0, 700) : a) + "\n  native : " + (b.Length > 700 ? b.Substring(0, 700) : b));
			}
		}
		public static int Main(string[] args)
		{
			if (!Terraria.PortDiag.TileKillBridge.Live) { Console.WriteLine("bridge not live"); return 2; }
			if (Environment.GetEnvironmentVariable("KT_DEBUG") == "1") { Salt = 5; M.netMode = 0; string d = Run(false, 500, M.UnderworldLayer + 1, false, false, false, 2, 58, 5, 58, out bool dt); Console.WriteLine("DEBUG " + d.Substring(0, Math.Min(1500, d.Length))); }
			int[] modes = { 0, 1, 2, 3, 4 };
			for (int k = 0; k < 60; k++)
				foreach (int center in Interesting)
					foreach (int mode in modes)
					{
						int flags = (int)(Hash((ulong)(k * 977 + center * 31 + mode)) % 512);
						int sel = (k + mode) % 6;
						Check(500, 600, sel == 1, sel == 2, sel == 3, mode, (ulong)(k * 131 + center * 7 + mode), k * 7 + 1, flags, center);
					}
			for (int ty = 0; ty < 760; ty++)
				foreach (int mode in modes) Check(500, 600, ty % 5 == 1, false, ty % 7 == 3, mode, (ulong)(ty * 3 + mode), ty % 13 + 1, (ty * 37 + mode) % 512, ty);
			foreach (var pos in new[] { (-1, 600), (500, -1), (4200, 600), (500, 1200), (0, 0), (1, 1), (0, 600), (4199, 1199), (500, 1), (500, 0) })
				foreach (int center in Interesting)
					foreach (int mode in modes) Check(pos.Item1, pos.Item2, false, false, false, mode, (ulong)(center + mode), 3, (center + mode * 5) % 512, center);
			// The hellstone and ash liquid rules at the underworld boundary (j > UnderworldLayer), every net mode.
			foreach (int jj in new[] { M.UnderworldLayer - 1, M.UnderworldLayer, M.UnderworldLayer + 1 })
				foreach (int center in new[] { 58, 230, 57, 481 })
					for (int f = 0; f < 512; f += 7) Check(500, jj, false, false, false, 2, (ulong)(f + center), f % 13 + 1, f, center);
			// 10b-9h2c: CanKillTile (three overloads), the ten wire tools, Wiring.Actuate.
			foreach (int center in Interesting)
				for (int k = 0; k < 40; k++)
					for (int op = 0; op < 14; op++) CheckTool(op, 500, 600 + (k == 39 ? -599 : 0), (ulong)(center * 13 + k), k * 3 + 1, (k * 37 + op) % 512, center, k % 2 == 0);
			foreach (var pos in new[] { (-1, 600), (500, -1), (4200, 600), (500, 1200), (0, 0), (500, 0) })
				for (int op = 0; op < 14; op++) CheckTool(op, pos.Item1, pos.Item2, 7, 3, 5, 21, false);
			// The tile above decides: every above type of the rule with every frame column (cactus 80, the tree rows, 323 palms), centre types around.
			foreach (int above in new[] { 80, 323, 5, 21, 26, 72, 77, 88, 467, 488 })
				for (int col = 0; col < 12; col++)
					foreach (int center in new[] { 0, 1, 80, 323, 5, 21 })
						for (int op = 11; op < 14; op++) { AboveType = above; AboveFrameX = col * 18 + (col > 9 ? 200 : 0); CheckTool(op, 500, 600, (ulong)(above + col), col + 1, 0, center, false); AboveType = -1; }
			Console.WriteLine("DONE cases " + cases + " mismatches " + bad + " (vanilla threw: " + threw + ")");
			return bad == 0 ? 0 : 1;
		}
	}
}
