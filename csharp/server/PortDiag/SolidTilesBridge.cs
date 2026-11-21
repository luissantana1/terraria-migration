using System;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static class SolidTilesBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_solid_tiles(int startX, int endX, int startY, int endY, int allowTopSurfaces, int maxTilesX, int maxTilesY, out int result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_solid_full_tiles(float x, float y, float sizeX, float sizeY, int maxTilesX, int maxTilesY, out int result);

	private static long _calls, _mismatches, _topCalls, _topMismatches, _fullCalls, _fullMismatches;
	private static string _firstMismatch;

	public static long Calls => _calls;
	public static long Mismatches => _mismatches;
	public static long TopCalls => _topCalls;
	public static long TopMismatches => _topMismatches;
	public static long FullCalls => _fullCalls;
	public static long FullMismatches => _fullMismatches;

	public static bool Compare(int startX, int endX, int startY, int endY, bool csharp)
	{
		return CompareCore(startX, endX, startY, endY, false, false, csharp);
	}

	public static bool CompareWithTop(int startX, int endX, int startY, int endY, bool allowTopSurfaces, bool csharp)
	{
		return CompareCore(startX, endX, startY, endY, allowTopSurfaces, true, csharp);
	}

	private static bool CompareCore(int startX, int endX, int startY, int endY, bool allowTopSurfaces, bool topOverload, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_solid_tiles(startX, endX, startY, endY, allowTopSurfaces ? 1 : 0, Main.maxTilesX, Main.maxTilesY, out int raw);
		if (topOverload) _topCalls++; else _calls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			if (topOverload) _topMismatches++; else _mismatches++;
			Mismatch("SolidTiles" + (topOverload ? "WithTop" : "") + " region=(" + startX + "," + endX + "," + startY + "," + endY + ") allowTopSurfaces=" + allowTopSurfaces + " csharp=" + csharp + " rust=" + rust + " status=" + status);
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	public static bool CompareFull(Vector2 position, Vector2 size, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_solid_full_tiles(position.X, position.Y, size.X, size.Y, Main.maxTilesX, Main.maxTilesY, out int raw);
		_fullCalls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			_fullMismatches++;
			Mismatch("SolidFullTiles position=(" + F(position.X) + "," + F(position.Y) + ") size=(" + F(size.X) + "," + F(size.Y) + ") csharp=" + csharp + " rust=" + rust + " status=" + status);
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	private static string F(float value) => value.ToString("R", System.Globalization.CultureInfo.InvariantCulture);

	private static void Mismatch(string detail)
	{
		if (_firstMismatch != null) return;
		_firstMismatch = "MISMATCH " + detail;
		Console.Error.WriteLine("[SOLID-TILES] " + _firstMismatch);
	}

	public static void Report()
	{
		if (!TileGridBridge.On) return;
		Console.WriteLine("[SOLID-TILES] summary calls=" + _calls + " mismatches=" + _mismatches + " top_calls=" + _topCalls + " top_mismatches=" + _topMismatches + " full_calls=" + _fullCalls + " full_mismatches=" + _fullMismatches + (_firstMismatch == null ? "" : " first=\"" + _firstMismatch + "\""));
	}
}
