using System;
using System.Globalization;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static class WaterCollisionBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_water_collision(float positionX, float positionY, float velocityX, float velocityY, int width, int height,
		int fallThrough, int fall2, int lavaWalk, int maxTilesX, int maxTilesY, out float resultX, out float resultY);

	private static long _calls;
	private static long _mismatches;
	private static string _firstMismatch;

	public static long Calls => _calls;
	public static long Mismatches => _mismatches;
	private static string F(float value) => value.ToString("R", CultureInfo.InvariantCulture);

	public static Vector2 Compare(Vector2 position, Vector2 velocity, int width, int height, bool fallThrough, bool fall2, bool lavaWalk, Vector2 csharp)
	{
		if (!TileGridBridge.On) return csharp;
		TileGridBridge.EnsureForReader();
		int status = trs_water_collision(position.X, position.Y, velocity.X, velocity.Y, width, height, fallThrough ? 1 : 0, fall2 ? 1 : 0,
			lavaWalk ? 1 : 0, Main.maxTilesX, Main.maxTilesY, out float rx, out float ry);
		_calls++;
		Vector2 rust = new Vector2(rx, ry);
		if (status != 0 || rust != csharp)
		{
			_mismatches++;
			if (_firstMismatch == null)
			{
				_firstMismatch = "MISMATCH WaterCollision call=" + _calls + " position=(" + F(position.X) + "," + F(position.Y) + ") velocity=("
					+ F(velocity.X) + "," + F(velocity.Y) + ") size=" + width + "x" + height + " fallThrough=" + fallThrough + " fall2=" + fall2
					+ " lavaWalk=" + lavaWalk + " csharp=(" + F(csharp.X) + "," + F(csharp.Y) + ") rust=(" + F(rx) + "," + F(ry) + ") status=" + status;
				Console.Error.WriteLine("[WATER-COLLISION] " + _firstMismatch);
			}
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	public static void Report()
	{
		if (TileGridBridge.On)
			Console.WriteLine("[WATER-COLLISION] calls=" + _calls + " mismatches=" + _mismatches + (_firstMismatch == null ? "" : " first=\"" + _firstMismatch + "\""));
	}
}
