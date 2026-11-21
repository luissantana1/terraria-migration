using System;
using System.Globalization;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static class LiquidContactBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_wet_collision(float x, float y, int width, int height, int maxTilesX, int maxTilesY, out int result, out int honey, out int shimmer);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_lava_collision(float x, float y, int width, int height, int maxTilesX, int maxTilesY, out int result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_drown_collision(float x, float y, int width, int height, float gravDir, int includeSlopes, int maxTilesX, int maxTilesY, out int result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_get_water_line(int x, int y, int maxTilesX, int maxTilesY, int iterate, out int result, out float height);

	public readonly struct WaterLineProbe
	{
		internal readonly bool Enabled;
		internal readonly bool Iterate;
		internal readonly int Status;
		internal readonly bool Result;
		internal readonly float Height;
		internal WaterLineProbe(bool enabled, bool iterate, int status, bool result, float height)
		{
			Enabled = enabled; Iterate = iterate; Status = status; Result = result; Height = height;
		}
	}

	private static long _wetCalls, _wetMismatches;
	private static long _lavaCalls, _lavaMismatches;
	private static long _drownCalls, _drownMismatches;
	private static long _waterLineCalls, _waterLineMismatches;
	private static long _iterateCalls, _iterateMismatches;
	private static string _firstMismatch;

	public static long WetCalls => _wetCalls;
	public static long WetMismatches => _wetMismatches;
	public static long LavaCalls => _lavaCalls;
	public static long LavaMismatches => _lavaMismatches;
	public static long DrownCalls => _drownCalls;
	public static long DrownMismatches => _drownMismatches;
	public static long WaterLineCalls => _waterLineCalls;
	public static long WaterLineMismatches => _waterLineMismatches;
	public static long IterateCalls => _iterateCalls;
	public static long IterateMismatches => _iterateMismatches;

	private static string F(float value) => value.ToString("R", CultureInfo.InvariantCulture);
	private static bool Live => Environment.GetEnvironmentVariable("RUST_LIVE") == "1";

	public static bool CompareWet(Vector2 position, int width, int height, bool csharp, bool csharpHoney, bool csharpShimmer)
	{
		if (!TileGridBridge.On) return csharp;
		TileGridBridge.EnsureForReader();
		int status = trs_wet_collision(position.X, position.Y, width, height, Main.maxTilesX, Main.maxTilesY, out int raw, out int rawHoney, out int rawShimmer);
		_wetCalls++;
		bool rust = raw != 0, rustHoney = rawHoney != 0, rustShimmer = rawShimmer != 0;
		if (status != 0 || rust != csharp || rustHoney != csharpHoney || rustShimmer != csharpShimmer)
		{
			_wetMismatches++;
			First("WetCollision call=" + _wetCalls + " position=(" + F(position.X) + "," + F(position.Y) + ") size=" + width + "x" + height
				+ " csharp=" + csharp + "/" + csharpHoney + "/" + csharpShimmer + " rust=" + rust + "/" + rustHoney + "/" + rustShimmer + " status=" + status);
		}
		bool useRust = Live && status == 0;
		Collision.honey = useRust ? rustHoney : csharpHoney;
		Collision.shimmer = useRust ? rustShimmer : csharpShimmer;
		return useRust ? rust : csharp;
	}

	public static bool CompareLava(Vector2 position, int width, int height, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		TileGridBridge.EnsureForReader();
		int status = trs_lava_collision(position.X, position.Y, width, height, Main.maxTilesX, Main.maxTilesY, out int raw);
		_lavaCalls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			_lavaMismatches++;
			First("LavaCollision call=" + _lavaCalls + " position=(" + F(position.X) + "," + F(position.Y) + ") size=" + width + "x" + height + " csharp=" + csharp + " rust=" + rust + " status=" + status);
		}
		return Live && status == 0 ? rust : csharp;
	}

	public static bool CompareDrown(Vector2 position, int width, int height, float gravDir, bool includeSlopes, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_drown_collision(position.X, position.Y, width, height, gravDir, includeSlopes ? 1 : 0, Main.maxTilesX, Main.maxTilesY, out int raw);
		_drownCalls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			_drownMismatches++;
			First("DrownCollision call=" + _drownCalls + " position=(" + F(position.X) + "," + F(position.Y) + ") size=" + width + "x" + height
				+ " gravDir=" + F(gravDir) + " includeSlopes=" + includeSlopes + " csharp=" + csharp + " rust=" + rust + " status=" + status);
		}
		return Live && status == 0 ? rust : csharp;
	}

	public static WaterLineProbe BeginWaterLine(int x, int y, bool iterate)
	{
		if (!TileGridBridge.On) return new WaterLineProbe(false, iterate, 0, false, 0f);
		TileGridBridge.EnsureForReader();
		int status = trs_get_water_line(x, y, Main.maxTilesX, Main.maxTilesY, iterate ? 1 : 0, out int raw, out float height);
		if (iterate) _iterateCalls++; else _waterLineCalls++;
		return new WaterLineProbe(true, iterate, status, raw != 0, height);
	}

	public static bool FinishWaterLine(WaterLineProbe probe, int x, int y, bool csharp, float csharpHeight, out float height)
	{
		height = csharpHeight;
		if (!probe.Enabled) return csharp;
		bool mismatch = probe.Status != 0 || probe.Result != csharp || !probe.Height.Equals(csharpHeight);
		if (mismatch)
		{
			if (probe.Iterate) _iterateMismatches++; else _waterLineMismatches++;
			long call = probe.Iterate ? _iterateCalls : _waterLineCalls;
			First((probe.Iterate ? "GetWaterLineIterate" : "GetWaterLine") + " call=" + call + " tile=(" + x + "," + y + ") csharp=" + csharp + "/" + F(csharpHeight)
				+ " rust=" + probe.Result + "/" + F(probe.Height) + " status=" + probe.Status);
		}
		if (Live && probe.Status == 0) { height = probe.Height; return probe.Result; }
		return csharp;
	}

	private static void First(string detail)
	{
		if (_firstMismatch != null) return;
		_firstMismatch = "MISMATCH " + detail;
		Console.Error.WriteLine("[LIQUID-CONTACT] " + _firstMismatch);
	}

	public static void Report()
	{
		if (!TileGridBridge.On) return;
		Console.WriteLine("[LIQUID-CONTACT] WetCollision calls=" + _wetCalls + " mismatches=" + _wetMismatches);
		Console.WriteLine("[LIQUID-CONTACT] LavaCollision calls=" + _lavaCalls + " mismatches=" + _lavaMismatches);
		Console.WriteLine("[LIQUID-CONTACT] DrownCollision calls=" + _drownCalls + " mismatches=" + _drownMismatches);
		Console.WriteLine("[LIQUID-CONTACT] GetWaterLine calls=" + _waterLineCalls + " mismatches=" + _waterLineMismatches);
		Console.WriteLine("[LIQUID-CONTACT] GetWaterLineIterate calls=" + _iterateCalls + " mismatches=" + _iterateMismatches);
		if (_firstMismatch != null) Console.WriteLine("[LIQUID-CONTACT] first=\"" + _firstMismatch + "\"");
	}
}
