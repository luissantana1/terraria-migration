using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static unsafe class LineSightBridge
{
	[StructLayout(LayoutKind.Sequential)]
	private struct NativePoint { public int X; public int Y; }

	private static long _hitLineCalls, _hitLineMismatches;
	private static long _specificWallCalls, _specificWallMismatches;
	private static long _wallLineCalls, _wallLineMismatches;
	private static long _wallSubstepCalls, _wallSubstepMismatches;
	private static long _specificSubstepCalls, _specificSubstepMismatches;
	private static string _firstMismatch;
	private static bool _wallRulesReady;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_hit_line(int x1, int y1, int x2, int y2, int ignoreX, int ignoreY, NativePoint* targets, int targetCount, int maxX, int maxY, out int result, out int outX, out int outY);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_any_wall_on_line(int x1, int y1, int x2, int y2, ushort wallId, int maxX, int maxY, out int result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_hit_line_wall(int x1, int y1, int x2, int y2, int maxX, int maxY, out int outX, out int outY);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_hit_wall_substep(int x, int y, out int result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_hit_specific_wall_substep(int x, int y, ushort wallId, out int result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_tile_grid_set_wall_house_rules(byte* rules, int len);

	public static long HitLineCalls => _hitLineCalls;
	public static long HitLineMismatches => _hitLineMismatches;
	public static long SpecificWallCalls => _specificWallCalls;
	public static long SpecificWallMismatches => _specificWallMismatches;
	public static long WallLineCalls => _wallLineCalls;
	public static long WallLineMismatches => _wallLineMismatches;
	public static long WallSubstepCalls => _wallSubstepCalls;
	public static long WallSubstepMismatches => _wallSubstepMismatches;
	public static long SpecificSubstepCalls => _specificSubstepCalls;
	public static long SpecificSubstepMismatches => _specificSubstepMismatches;

	public static bool CompareWallSubstep(int x, int y, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		EnsureWallRules();
		int status = trs_hit_wall_substep(x, y, out int raw);
		_wallSubstepCalls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp) { _wallSubstepMismatches++; First("HitWallSubstep call=" + _wallSubstepCalls + " tile=(" + x + "," + y + ") csharp=" + csharp + " rust=" + rust + " status=" + status); }
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	public static bool CompareSpecificWallSubstep(int x, int y, ushort wallId, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		int status = trs_hit_specific_wall_substep(x, y, wallId, out int raw);
		_specificSubstepCalls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp) { _specificSubstepMismatches++; First("HitSpecificWallSubstep call=" + _specificSubstepCalls + " tile=(" + x + "," + y + ") wall=" + wallId + " csharp=" + csharp + " rust=" + rust + " status=" + status); }
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	public static bool CompareHitLine(int x1, int y1, int x2, int y2, int ignoreX, int ignoreY, List<Point> targets, bool csharp, Point csharpPoint, out Point col)
	{
		col = csharpPoint;
		if (!TileGridBridge.On || targets == null) return csharp;
		SolidCollisionBridge.EnsureRules();
		int count = targets.Count;
		NativePoint* packed = stackalloc NativePoint[Math.Max(1, count)];
		for (int i = 0; i < count; i++) { packed[i].X = targets[i].X; packed[i].Y = targets[i].Y; }
		int status = trs_hit_line(x1, y1, x2, y2, ignoreX, ignoreY, packed, count, Main.maxTilesX, Main.maxTilesY, out int raw, out int rx, out int ry);
		_hitLineCalls++;
		bool rust = raw != 0;
		Point rustPoint = new Point(rx, ry);
		Record("HitLine", _hitLineCalls, ref _hitLineMismatches, status, csharp, rust, csharpPoint, rustPoint,
			"from=(" + x1 + "," + y1 + ") to=(" + x2 + "," + y2 + ") ignore=(" + ignoreX + "," + ignoreY + ") targets=" + count);
		if (Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0) { col = rustPoint; return rust; }
		return csharp;
	}

	public static bool CompareAnyWall(int x1, int y1, int x2, int y2, ushort wallId, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		int status = trs_any_wall_on_line(x1, y1, x2, y2, wallId, Main.maxTilesX, Main.maxTilesY, out int raw);
		_specificWallCalls++;
		bool rust = raw != 0;
		if (status != 0 || rust != csharp)
		{
			_specificWallMismatches++;
			First("AnyWallOfTypeOnLine call=" + _specificWallCalls + " from=(" + x1 + "," + y1 + ") to=(" + x2 + "," + y2 + ") wall=" + wallId + " csharp=" + csharp + " rust=" + rust + " status=" + status);
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	public static Point CompareHitLineWall(int x1, int y1, int x2, int y2, Point csharp)
	{
		if (!TileGridBridge.On) return csharp;
		EnsureWallRules();
		int status = trs_hit_line_wall(x1, y1, x2, y2, Main.maxTilesX, Main.maxTilesY, out int rx, out int ry);
		_wallLineCalls++;
		Point rust = new Point(rx, ry);
		if (status != 0 || rust != csharp)
		{
			_wallLineMismatches++;
			First("HitLineWall call=" + _wallLineCalls + " from=(" + x1 + "," + y1 + ") to=(" + x2 + "," + y2 + ") csharp=" + csharp + " rust=" + rust + " status=" + status);
		}
		return Environment.GetEnvironmentVariable("RUST_LIVE") == "1" && status == 0 ? rust : csharp;
	}

	private static void EnsureWallRules()
	{
		if (_wallRulesReady) return;
		SolidCollisionBridge.EnsureRules();
		byte* packed = stackalloc byte[Main.wallHouse.Length];
		for (int i = 0; i < Main.wallHouse.Length; i++) packed[i] = Main.wallHouse[i] ? (byte)1 : (byte)0;
		int status = trs_tile_grid_set_wall_house_rules(packed, Main.wallHouse.Length);
		if (status != 0) throw new InvalidOperationException("native wall-house rule setup failed status=" + status);
		_wallRulesReady = true;
	}

	private static void Record(string name, long call, ref long mismatches, int status, bool csharp, bool rust, Point csharpPoint, Point rustPoint, string inputs)
	{
		if (status == 0 && csharp == rust && csharpPoint == rustPoint) return;
		mismatches++;
		First(name + " call=" + call + " " + inputs + " csharp=" + csharp + "/" + csharpPoint + " rust=" + rust + "/" + rustPoint + " status=" + status);
	}

	private static void First(string detail)
	{
		if (_firstMismatch != null) return;
		_firstMismatch = "MISMATCH " + detail;
		Console.Error.WriteLine("[LINE-SIGHT] " + _firstMismatch);
	}

	public static void Report()
	{
		if (!TileGridBridge.On) return;
		Console.WriteLine("[LINE-SIGHT] HitLine calls=" + _hitLineCalls + " mismatches=" + _hitLineMismatches);
		Console.WriteLine("[LINE-SIGHT] AnyWallOfTypeOnLine calls=" + _specificWallCalls + " mismatches=" + _specificWallMismatches);
		Console.WriteLine("[LINE-SIGHT] HitLineWall calls=" + _wallLineCalls + " mismatches=" + _wallLineMismatches);
		Console.WriteLine("[LINE-SIGHT] HitWallSubstep calls=" + _wallSubstepCalls + " mismatches=" + _wallSubstepMismatches);
		Console.WriteLine("[LINE-SIGHT] HitSpecificWallSubstep calls=" + _specificSubstepCalls + " mismatches=" + _specificSubstepMismatches);
		if (_firstMismatch != null) Console.WriteLine("[LINE-SIGHT] first=\"" + _firstMismatch + "\"");
	}
}
