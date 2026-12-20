using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Terraria.ID;

namespace Terraria.PortDiag;

// The census arena (plans/72, round 8 sub-step a): the box of sky beside spawn that PlayerCensus builds at runtime (floor, hook ceiling, ramp with
// slopes and half bricks, stairs, rope, spikes, platforms, four liquid pools, a minecart track). Split out of PlayerCensus.cs unchanged so the vanilla
// capture probe and the linked host build the same arena (compiled by the server, the host and tools/build-vanilla-capture.sh).
internal static class CensusArena
{
	internal static int Ax, Floor, TrackRow;
	internal static bool Built;
	internal static string Note = "not built";

	internal static Tile At(int x, int y)
	{
		Tile t = Main.tile[x, y];
		if (t == null) throw new InvalidOperationException("PLAYER_CENSUS: null tile at " + x + "," + y);
		return t;
	}

	internal static void Solid(int x, int y, ushort type = TileID.GrayBrick, byte slope = 0, bool half = false)
	{
		Tile t = At(x, y);
		t.ClearEverything();
		t.type = type;
		t.active(active: true);
		if (slope != 0) t.slope(slope);
		if (half) t.halfBrick(halfBrick: true);
	}

	internal static void Fill(int x, int y, int liquidType)
	{
		Tile t = At(x, y);
		t.ClearEverything();
		t.liquid = byte.MaxValue;
		t.liquidType(liquidType);
	}

	internal static void Build()
	{
		int width = 152;
		int x0 = Main.spawnTileX + 70;
		if (x0 + width + 50 >= Main.maxTilesX) x0 = Main.spawnTileX - 70 - width;
		Ax = x0;
		Floor = Main.spawnTileY - 40;
		int top = Floor - 60, bottom = Floor + 12;
		if (Ax < 50 || top < 50 || bottom >= Main.maxTilesY - 50) throw new InvalidOperationException("PLAYER_CENSUS: arena out of the world (" + Ax + "," + top + ")");
		for (int x = Ax - 2; x <= Ax + width; x++)
			for (int y = top; y <= bottom; y++)
				At(x, y).ClearEverything();
		// Floor (two rows) and end walls.
		for (int x = Ax - 1; x <= Ax + width - 1; x++) { Solid(x, Floor); Solid(x, Floor + 1); }
		for (int y = Floor - 50; y < Floor; y++) { Solid(Ax - 1, y); Solid(Ax + width - 1, y); }
		// Hook ceiling over the start area (x 2..28, row floor-14).
		for (int x = Ax + 2; x <= Ax + 28; x++) Solid(x, Floor - 14);
		// Ramp: up with slopes (x 32..37, heights 1..6), plateau, down with slopes (x 43..48), half bricks on the edges.
		for (int k = 0; k < 6; k++)
		{
			int h = k + 1;
			for (int y = 1; y <= h; y++) Solid(Ax + 32 + k, Floor - y, TileID.GrayBrick, y == h ? (byte)2 : (byte)0);
		}
		for (int x = Ax + 38; x <= Ax + 42; x++) for (int y = 1; y <= 6; y++) Solid(x, Floor - y);
		for (int k = 0; k < 6; k++)
		{
			int h = 6 - k;
			for (int y = 1; y <= h; y++) Solid(Ax + 43 + k, Floor - y, TileID.GrayBrick, y == h ? (byte)1 : (byte)0);
		}
		Solid(Ax + 31, Floor - 1, TileID.GrayBrick, 0, half: true);
		Solid(Ax + 49, Floor - 1, TileID.GrayBrick, 0, half: true);
		// Plain stairs (one-tile steps, no slopes): up x 51..55, down x 56..60.
		for (int k = 0; k < 5; k++) for (int y = 1; y <= k + 1; y++) Solid(Ax + 51 + k, Floor - y);
		for (int k = 0; k < 5; k++) for (int y = 1; y <= 5 - k; y++) Solid(Ax + 56 + k, Floor - y);
		// Not in the oracle census (PLAYER_CENSUS=1): framing changes tiles the census sim reads, and its output is the identity baseline.
		bool frameArena = Environment.GetEnvironmentVariable("PLAYER_CENSUS") != "1";
		// ABI 33: a wood wall patch for the hammer phase (x 12..13, rows floor-3..floor-1).
		for (int x = Ax + 12; x <= Ax + 13; x++) for (int y = Floor - 3; y <= Floor - 1; y++) { At(x, y).wall = WallID.Wood; }
		if (frameArena) for (int x = Ax + 11; x <= Ax + 14; x++) for (int y = Floor - 4; y <= Floor; y++) WorldGen.SquareWallFrame(x, y, true);
		// Rope column hanging from the ceiling (x 5, rows floor-13..floor-3) and a spike patch on the floor (x 61..63).
		for (int y = Floor - 13; y <= Floor - 3; y++) Solid(Ax + 5, y, TileID.Rope);
		for (int x = Ax + 61; x <= Ax + 63; x++) Solid(x, Floor - 1, TileID.Spikes);
		// Platform row (x 64..76, row floor-8).
		for (int x = Ax + 64; x <= Ax + 76; x++) Solid(x, Floor - 8, TileID.Platforms);
		// Pools: interior x px..px+11, rows floor..floor+5, bottom floor+6, side walls px-1 / px+12.
		int[] pools = { Ax + 84, Ax + 100, Ax + 116, Ax + 132 };
		for (int k = 0; k < pools.Length; k++)
		{
			int px = pools[k];
			for (int y = Floor; y <= Floor + 6; y++) { Solid(px - 1, y); Solid(px + 12, y); }
			for (int x = px - 1; x <= px + 12; x++) Solid(x, Floor + 6);
			for (int x = px; x <= px + 11; x++) for (int y = Floor; y <= Floor + 5; y++) Fill(x, y, k); // 0 water, 1 lava, 2 honey, 3 shimmer
		}
		// ABI 42 unit 47: a minecart track in the air (x 100..140, row floor-30) with a one-row rise at x 118..122, framed
		// by pristine FrameTrack, then a right booster (x 105), a pressure plate (x 112) and a left booster (x 130).
		TrackRow = Floor - 30;
		// Vanilla placement frames what it places (WorldGen.PlaceTile -> SquareTileFrame); the direct writes above do not, so frame the
		// whole rectangle once: blocks get their seams and variants, platforms and rope their sprites.
		if (frameArena) for (int x = Ax - 2; x <= Ax + width + 2; x++) for (int y = Floor - 22; y <= Floor + 8; y++) if (WorldGen.InWorld(x, y, 2) && Main.tile[x, y] != null && Main.tile[x, y].active()) WorldGen.TileFrame(x, y, true, true);
		var track = new List<Point>();
		for (int x = Ax + 100; x <= Ax + 140; x++)
		{
			int y = x >= Ax + 118 && x <= Ax + 122 ? TrackRow - 1 : TrackRow;
			Tile t = At(x, y);
			t.ClearEverything();
			t.type = TileID.MinecartTrack;
			t.active(active: true);
			t.frameX = 0;
			t.frameY = -1;
			track.Add(new Point(x, y));
		}
		for (int k = 0; k < 2; k++) foreach (Point q in track) Minecart.FrameTrack(q.X, q.Y, pound: false);
		At(Ax + 105, TrackRow).frameX = 30;
		At(Ax + 112, TrackRow).frameX = 21;
		At(Ax + 130, TrackRow).frameX = 31;
		Built = true;
		Note = "arena x " + Ax + ".." + (Ax + width) + " floor row " + Floor + " (spawn " + Main.spawnTileX + "," + Main.spawnTileY + ")";
		Console.WriteLine("[PLAYER-CENSUS] " + Note);
	}

}
