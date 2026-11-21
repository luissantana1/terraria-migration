using System;
using System.Globalization;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static class WorldPointSolidBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_is_world_point_solid(float x, float y, int treatPlatformsAsNonSolid, int maxTilesX, int maxTilesY, int tileIdCount, out int result);

	private static long _calls;
	private static long _mismatches;
	private static string _firstMismatch;

	public static long Calls => _calls;
	public static long Mismatches => _mismatches;

	public static bool Compare(Vector2 position, bool treatPlatformsAsNonSolid, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_is_world_point_solid(position.X, position.Y, treatPlatformsAsNonSolid ? 1 : 0, Main.maxTilesX, Main.maxTilesY, Terraria.ID.TileID.Count, out int raw);
		_calls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			_mismatches++;
			if (_firstMismatch == null)
			{
				_firstMismatch = "MISMATCH IsWorldPointSolid call=" + _calls + " position=(" + position.X.ToString("R", CultureInfo.InvariantCulture) + "," + position.Y.ToString("R", CultureInfo.InvariantCulture) + ") treatPlatformsAsNonSolid=" + treatPlatformsAsNonSolid + " csharp=" + csharp + " rust=" + rust + " status=" + status;
				Console.Error.WriteLine("[WORLD-POINT-SOLID] " + _firstMismatch);
			}
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	public static void Report()
	{
		if (TileGridBridge.On)
			Console.WriteLine("[WORLD-POINT-SOLID] summary calls=" + _calls + " mismatches=" + _mismatches + (_firstMismatch == null ? "" : " first=\"" + _firstMismatch + "\""));
	}
}
