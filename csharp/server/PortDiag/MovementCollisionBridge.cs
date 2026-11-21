using System;
using System.Globalization;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static class MovementCollisionBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_collision(int mode, float px, float py, float vx, float vy,
		int width, int height, int fallThrough, int fall2, int gravDir, int ignoreDoors,
		int ignoreAetheriumPlatforms, int hoik, int maxTilesX, int maxTilesY,
		out float rx, out float ry, out int up, out int down);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_walk_down_slope(float px, float py, float vx, float vy, int width,
		int height, float gravity, int maxTilesX, int maxTilesY, out Vector4 result);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_slope_collision(float px, float py, float vx, float vy, int width,
		int height, float gravity, int fall, int ignoreAetherium, int maxTilesX, int maxTilesY,
		out Vector4 result, out int stair, out int stairFall, out int sloping, out int up, out int down);

	private static long _tileCalls, _tileMismatches, _noSlopeCalls, _noSlopeMismatches, _slopeCalls, _slopeMismatches, _walkCalls, _walkMismatches;
	private static string _firstMismatch;
	public static long TileCalls => _tileCalls;
	public static long TileMismatches => _tileMismatches;
	public static long NoSlopeCalls => _noSlopeCalls;
	public static long NoSlopeMismatches => _noSlopeMismatches;
	public static long SlopeCalls => _slopeCalls;
	public static long SlopeMismatches => _slopeMismatches;
	public static long WalkCalls => _walkCalls;
	public static long WalkMismatches => _walkMismatches;
	private static string F(float value) => value.ToString("R", CultureInfo.InvariantCulture);

	public static Vector2 CompareTile(Vector2 position, Vector2 velocity, int width, int height,
		bool fallThrough, bool fall2, int gravDir, bool ignoreDoors, bool ignoreAetheriumPlatforms,
		bool hoik, Vector2 csharp, bool csharpUp, bool csharpDown)
	{
		return Compare(0, "TileCollision", position, velocity, width, height, fallThrough, fall2,
			gravDir, ignoreDoors, ignoreAetheriumPlatforms, hoik, csharp, csharpUp, csharpDown);
	}

	public static Vector2 CompareNoSlope(Vector2 position, Vector2 velocity, int width, int height,
		bool fallThrough, bool fall2, Vector2 csharp, bool csharpUp, bool csharpDown)
	{
		return Compare(1, "noSlopeCollision", position, velocity, width, height, fallThrough, fall2,
			1, false, false, false, csharp, csharpUp, csharpDown);
	}

	public static Vector4 CompareWalk(Vector2 position, Vector2 velocity, int width, int height, float gravity, Vector4 csharp)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_walk_down_slope(position.X, position.Y, velocity.X, velocity.Y, width, height, gravity, Main.maxTilesX, Main.maxTilesY, out Vector4 rust);
		_walkCalls++;
		if (status != 0 || rust != csharp) { _walkMismatches++; Record("WalkDownSlope size=" + width + "x" + height + " tiles=" + DescribeTiles(position, width, height), status, position, velocity, csharp, rust); }
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	public static Vector4 CompareSlope(Vector2 position, Vector2 velocity, int width, int height, float gravity,
		bool fall, bool ignoreAetherium, Vector4 csharp, bool csharpStair, bool csharpStairFall,
		bool csharpSloping, bool csharpUp, bool csharpDown)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_slope_collision(position.X, position.Y, velocity.X, velocity.Y, width, height, gravity,
			fall ? 1 : 0, ignoreAetherium ? 1 : 0, Main.maxTilesX, Main.maxTilesY, out Vector4 rust,
			out int rs, out int rsf, out int rsl, out int ru, out int rd);
		bool rustStair=rs!=0, rustStairFall=rsf!=0, rustSloping=rsl!=0, rustUp=ru!=0, rustDown=rd!=0;
		_slopeCalls++;
		if (status != 0 || rust != csharp || rustStair != csharpStair || rustStairFall != csharpStairFall
			|| rustSloping != csharpSloping || rustUp != csharpUp || rustDown != csharpDown)
		{
			_slopeMismatches++; Record("SlopeCollision flags csharp=" + csharpStair + "," + csharpStairFall + "," + csharpSloping + "," + csharpUp + "," + csharpDown
				+ " rust=" + rustStair + "," + rustStairFall + "," + rustSloping + "," + rustUp + "," + rustDown, status, position, velocity, csharp, rust);
		}
		if (Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0)
		{
			Collision.stair=rustStair; Collision.stairFall=rustStairFall; Collision.sloping=rustSloping; Collision.up=rustUp; Collision.down=rustDown;
			return rust;
		}
		return csharp;
	}

	private static void Record(string name, int status, Vector2 position, Vector2 velocity, Vector4 csharp, Vector4 rust)
	{
		if (_firstMismatch != null) return;
		_firstMismatch = "MISMATCH " + name + " position=(" + F(position.X) + "," + F(position.Y) + ") velocity=(" + F(velocity.X) + "," + F(velocity.Y)
			+ ") csharp=(" + F(csharp.X) + "," + F(csharp.Y) + "," + F(csharp.Z) + "," + F(csharp.W) + ") rust=(" + F(rust.X) + "," + F(rust.Y) + "," + F(rust.Z) + "," + F(rust.W) + ") status=" + status;
		Console.Error.WriteLine("[MOVEMENT-COLLISION] " + _firstMismatch);
	}

	private static string DescribeTiles(Vector2 position, int width, int height)
	{
		string result=""; int x0=(int)(position.X/16f), x1=(int)((position.X+width)/16f), y0=(int)((position.Y+height+4f)/16f);
		for(int x=x0;x<=x1;x++) for(int y=y0;y<=y0+1;y++){Tile t=Main.tile[x,y];result += "["+x+","+y+":"+(t==null?"null":t.type+"/"+t.sTileHeader+"/"+t.slope()+"/"+t.halfBrick())+"]";}return result;
	}

	private static Vector2 Compare(int mode, string name, Vector2 position, Vector2 velocity, int width,
		int height, bool fallThrough, bool fall2, int gravDir, bool ignoreDoors,
		bool ignoreAetheriumPlatforms, bool hoik, Vector2 csharp, bool csharpUp, bool csharpDown)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_tile_collision(mode, position.X, position.Y, velocity.X, velocity.Y, width,
			height, fallThrough ? 1 : 0, fall2 ? 1 : 0, gravDir, ignoreDoors ? 1 : 0,
			ignoreAetheriumPlatforms ? 1 : 0, hoik ? 1 : 0, Main.maxTilesX, Main.maxTilesY,
			out float rx, out float ry, out int rawUp, out int rawDown);
		Vector2 rust = new Vector2(rx, ry);
		bool rustUp = rawUp != 0, rustDown = rawDown != 0;
		if (mode == 0) _tileCalls++; else _noSlopeCalls++;
		if (status != 0 || rust != csharp || rustUp != csharpUp || rustDown != csharpDown)
		{
			if (mode == 0) _tileMismatches++; else _noSlopeMismatches++;
			if (_firstMismatch == null)
			{
				_firstMismatch = "MISMATCH " + name + " position=(" + F(position.X) + "," + F(position.Y)
					+ ") velocity=(" + F(velocity.X) + "," + F(velocity.Y) + ") size=" + width + "x"
					+ height + " csharp=(" + F(csharp.X) + "," + F(csharp.Y) + "," + csharpUp + ","
					+ csharpDown + ") rust=(" + F(rx) + "," + F(ry) + "," + rustUp + "," + rustDown
					+ ") status=" + status;
				Console.Error.WriteLine("[MOVEMENT-COLLISION] " + _firstMismatch);
			}
		}
		if (Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0)
		{
			Collision.up = rustUp;
			Collision.down = rustDown;
			return rust;
		}
		return csharp;
	}

	public static void Report()
	{
		if (TileGridBridge.On)
			Console.WriteLine("[MOVEMENT-COLLISION] tile_calls=" + _tileCalls + " tile_mismatches="
				+ _tileMismatches + " no_slope_calls=" + _noSlopeCalls + " no_slope_mismatches="
				+ _noSlopeMismatches + " slope_calls=" + _slopeCalls + " slope_mismatches=" + _slopeMismatches
				+ " walk_calls=" + _walkCalls + " walk_mismatches=" + _walkMismatches + (_firstMismatch == null ? "" : " first=\"" + _firstMismatch + "\""));
	}
}
