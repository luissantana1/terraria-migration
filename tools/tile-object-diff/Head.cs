using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.Enums;
using Terraria.ID;
using Terraria.ObjectData;
using M = Terraria.Main;

namespace Microsoft.Xna.Framework
{
	public struct Vector2 { public float X, Y; public Vector2(float x, float y) { X = x; Y = y; } }
	public struct Point { public int X, Y; public Point(int x, int y) { X = x; Y = y; } }
	public struct Rectangle { public int X, Y, Width, Height; public Rectangle(int x, int y, int w, int h) { X = x; Y = y; Width = w; Height = h; } }
}
namespace Terraria.DataStructures
{
	[Flags] public enum TileDataType { Tile = 1, TilePaint = 2, Liquid = 4, Slope = 8, Wiring = 16, Actuator = 32, Wall = 64, WallPaint = 128 }
}
namespace Terraria.Enums { public enum LiquidPlacement { Allowed, NotAllowed, OnlyInFullLiquid, OnlyInLiquid } }

namespace Terraria
{
	public partial struct TileObject
	{
		public int xCoord, yCoord, type, style, alternate, random;
		public static TileObject Empty = default;
		public static TileObjectPreviewData objectPreview = new TileObjectPreviewData();
#include_tileobject
	}
	public static class Framing
	{
		public static Tile GetTileSafely(int i, int j)
		{
			if (!WorldGen.InWorld(i, j)) return new Tile();
			Tile tile = Main.tile[i, j];
			if (tile == null) { tile = new Tile(); Main.tile[i, j] = tile; }
			return tile;
		}
	}
	public static class NetMessage { public static void SendData(int msgType, int remoteClient = -1, int ignoreClient = -1, object text = null, int number = 0, float number2 = 0f, float number3 = 0f) { Program.Log("SendData(" + msgType + "," + number2 + "," + number3 + ")"); } }
}
namespace Terraria.ObjectData
{
	public class TileObjectData
	{
		public int Width, Height, RandomStyleRange, AlternatesCount, StyleWrapLimit, StyleLineSkip, CoordinateFullWidth, CoordinateFullHeight, CoordinateWidth, CoordinatePadding;
		public Point16 Origin; public TileObjectDirection Direction; public AnchorData AnchorTop, AnchorBottom, AnchorLeft, AnchorRight;
		public bool AnchorWall, FlattenAnchors, StyleHorizontal; public int[] SpecificRandomStyles, CoordinateHeights;
		public PlacementHook HookPlaceOverride, HookCheckIfCanPlace; public LiquidPlacement WaterPlacement; public int H, Alt;
		public static int PlatformFrameWidth() => 54;
		static ulong Hash(ulong a) { a ^= a >> 33; a *= 0xff51afd7ed558ccdUL; a ^= a >> 33; a *= 0xc4ceb9fe1a85ec53UL; a ^= a >> 33; return a; }
		static AnchorData Anch(ulong h, int salt, bool horizontalStart)
		{
			ulong g = Hash(h + (ulong)salt);
			int count = (int)(g % 4);
			if (count == 0 && (g >> 8) % 3 != 0) count = 1;
			int start = (int)((g >> 12) % 3) - 1;
			int ty = (int)(Hash(g) & 0xfff);
			if ((g >> 20) % 4 == 0) ty |= 0x10;
			return new AnchorData((AnchorType)ty, count, start);
		}
		public static TileObjectData GetTileData(int type, int style, int alternate = 0)
		{
			if (type < 0 || type >= 754) throw new ArgumentOutOfRangeException("type");
			if (style < 0) throw new ArgumentOutOfRangeException("style");
			if (type % 11 == 0 && style % 3 == 0) return null;
			ulong h = Hash((ulong)(type * 1009 + style * 31 + 7));
			var d = new TileObjectData { H = (int)(h & 0xffffff) };
			d.Width = 1 + (int)(h % 4); d.Height = 1 + (int)((h >> 4) % 4);
			d.Origin = new Point16((int)((h >> 8) % (ulong)d.Width), (int)((h >> 10) % (ulong)d.Height));
			d.AlternatesCount = (int)((h >> 12) % 3);
			int alt = alternate - 1;
			if (alt >= 0 && alt < d.AlternatesCount)
			{
				// an alternate: a different origin and direction, as the real table has
				d.Alt = alternate; d.Origin = new Point16((int)((h >> (14 + alternate)) % (ulong)d.Width), (int)((h >> (16 + alternate)) % (ulong)d.Height));
				d.Direction = (TileObjectDirection)(1 + (alternate % 2));
				h = Hash(h + (ulong)alternate);
			}
			else d.Direction = (h >> 40) % 5 == 0 ? TileObjectDirection.PlaceLeft : TileObjectDirection.None;
			d.AnchorTop = Anch(h, 1, false); d.AnchorBottom = Anch(h, 2, false); d.AnchorLeft = Anch(h, 3, true); d.AnchorRight = Anch(h, 4, true);
			if ((h >> 24) % 3 == 0) d.AnchorTop = new AnchorData(AnchorType.None, 0, 0);
			if ((h >> 26) % 3 == 0) d.AnchorLeft = new AnchorData(AnchorType.None, 0, 0);
			d.AnchorWall = (h >> 28) % 4 == 0; d.FlattenAnchors = (h >> 30) % 3 == 0; d.StyleHorizontal = (h >> 32) % 2 == 0;
			d.StyleWrapLimit = (h >> 34) % 3 == 0 ? 2 + (int)((h >> 36) % 3) : 0; d.StyleLineSkip = 1 + (int)((h >> 38) % 3);
			d.CoordinateWidth = 16; d.CoordinatePadding = 2; d.CoordinateFullWidth = d.Width * 18; d.CoordinateFullHeight = d.Height * 18;
			d.CoordinateHeights = new int[d.Height]; for (int i = 0; i < d.Height; i++) d.CoordinateHeights[i] = 16 + (i & 1);
			d.RandomStyleRange = (h >> 42) % 4 == 0 ? 1 + (int)((h >> 44) % 4) : 0;
			if ((h >> 46) % 7 == 0) d.SpecificRandomStyles = new[] { style + 1, style, style + 2 };
			ulong t = h;
			if ((t >> 50) % 9 == 0) d.HookPlaceOverride = new PlacementHook((x, y, ty, st, dir, alt2) => { Terraria.Program.Log("PlaceHook(" + x + "," + y + "," + ty + "," + st + "," + dir + "," + alt2 + ")"); return (x + y + ty) & 1; }, 1, 0, (t >> 55) % 2 == 0);
			if ((t >> 52) % 5 == 0) d.HookCheckIfCanPlace = new PlacementHook((x, y, ty, st, dir, alt2) => { Terraria.Program.Log("CheckHook(" + x + "," + y + "," + ty + "," + st + "," + dir + "," + alt2 + ")"); return (x + y + dir + alt2) & 1; }, 0, (int)((t >> 58) % 2), (t >> 56) % 2 == 0);
			d.WaterPlacement = (LiquidPlacement)((type * 3 + style) % 4);
			return d;
		}
		public bool LiquidPlace(Tile t) { if (t == null) return false; if (t.liquid > 0) return ((H >> 3) & 1) == 0 && t.liquid < 150; return true; }
		public bool isValidTileAnchor(int type) => (type * 7 + H) % 3 != 0;
		public bool isValidWallAnchor(int wall) => wall != 0 && (wall + H) % 5 != 0;
		public bool isValidAlternateAnchor(int type) => (type + H) % 4 == 0;
		public int CalculatePlacementStyle(int style, int alternate, int random) { int n = style * 3 + (H & 1); if (random >= 0) n += random; return n; }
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
	public class Player { public int direction = 1; }
	public static class Collision { public static bool EmptyTile(int i, int j, bool ignoreTiles = false) { return ((i * 5 + j * 3) & 3) == 0; } }
	public static class Minecart { public static void PlaceTrack(Tile t, int style) { Program.Log("PlaceTrack(" + t.type + "," + style + ")"); } }
	public static class Dust { public static int NewDust(Vector2 p, int w, int h, int type, float sx = 0f, float sy = 0f, int alpha = 0, object c = null, float scale = 1f) { Program.Log("NewDust(" + p.X + "," + p.Y + "," + type + ")"); return 1; } }
	public class Tile
	{
		public ushort type, wall; public short frameX, frameY; public byte liquid, slp, col; public bool act, half, checking;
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
		public string Dump() => type + "/" + wall + "/" + frameX + "/" + frameY + "/" + liquid + "/" + slp + "/" + col + "/" + act + "/" + half + "/" + checking;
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
		public static int maxTilesX = 4200, maxTilesY = 1200, netMode;
		public static bool[] tileNoAttach = new bool[800], tileTable = new bool[800];
		public static double rockLayer = 700, worldSurface = 500;
		public static bool remixWorld, notTheBeesWorld, dontStarveWorld, tenthAnniversaryWorld;
		public static Tile[,] tile = new Tile[4300, 1300];
		public static bool[] tileSolid = new bool[800], tileCut = new bool[800], tileFrameImportant = new bool[800], tileSolidTop = new bool[800], tileMoss = new bool[800], tileAlch = new bool[800];
		public static Player[] player = { new Player { direction = 1 }, new Player { direction = -1 } };
		public static UnifiedRandom rand;
		static Main()
		{
			for (int t = 0; t < 800; t++) { tileSolid[t] = t % 5 != 4; tileCut[t] = t % 7 == 3; tileFrameImportant[t] = t % 4 == 1; tileNoAttach[t] = t % 9 == 5; tileTable[t] = t % 13 == 4; tileSolidTop[t] = t % 11 == 2; }
			foreach (int t in new[] { 179, 381, 534, 536, 539, 625, 627, 180, 181, 182, 183 }) tileMoss[t] = true;
			foreach (int t in new[] { 82, 83, 84 }) tileAlch[t] = true;
		}
	}
	public static partial class WorldGen
	{
		public static UnifiedRandom genRand => Main.rand;
		public static volatile bool isGeneratingOrLoadingWorld;
		public static bool remixWorldGen;
		public static bool InWorld(int x, int y, int fluff = 0) => x >= fluff && x < Main.maxTilesX - fluff && y >= fluff && y < Main.maxTilesY - fluff;
		public static void KillTile(int i, int j, bool fail = false, bool effectOnly = false, bool noItem = false) { Program.Log("KillTile(" + i + "," + j + ")"); if (Main.tile[i, j] != null && ((i + j) & 1) == 0) Main.tile[i, j].act = false; }
		public static bool SlopeTile(int i, int j, int slope = 0, bool noEffects = false, bool quiet = true) { Program.Log("SlopeTile(" + i + "," + j + ")"); if (Main.tile[i, j] != null) { Main.tile[i, j].slp = 0; Main.tile[i, j].half = false; } return true; }
		public static bool PlatformProperTopFrame(short frameX) { Program.Log("ProperTop(" + frameX + ")"); return ((frameX / 54) & 1) == 0; }
#include_helpers
#include_method
#include_replaceable
	}
}

