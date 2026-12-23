using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static unsafe class CanHitBridge
{
	[StructLayout(LayoutKind.Sequential)]
	internal struct CheckEntry { public int X; public int Y; public byte Outcome; public byte R0, R1, R2; }

	public sealed class CheckRecorder
	{
		private readonly Utils.TileActionAttempt _inner;
		internal readonly List<CheckEntry> Entries = new List<CheckEntry>();
		internal CheckRecorder(Utils.TileActionAttempt inner) { _inner = inner; }
		public bool Invoke(int x, int y)
		{
			try { bool result = _inner(x, y); Entries.Add(new CheckEntry { X = x, Y = y, Outcome = result ? (byte)1 : (byte)0 }); return result; }
			catch { Entries.Add(new CheckEntry { X = x, Y = y, Outcome = 2 }); throw; }
		}
	}

	private static long _canHitCalls;
	private static long _canHitMismatches;
	private static long _canHitLineCalls;
	private static long _canHitLineMismatches;
	private static long _canHitCheckCalls;
	private static long _canHitCheckMismatches;
	private static string _firstMismatch;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_can_hit(int p1x, int p1y, int w1, int h1, int p2x, int p2y, int w2, int h2, int maxTilesX, int maxTilesY, out int result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_can_hit_line(float p1x, float p1y, int w1, int h1, float p2x, float p2y, int w2, int h2, int maxTilesX, int maxTilesY, out int result);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)]
	private static extern int trs_can_hit_with_check(float p1x, float p1y, int w1, int h1, float p2x, float p2y, int w2, int h2, CheckEntry* tape, int tapeCount, int maxTilesX, int maxTilesY, out int result);

	public static long CanHitCalls => _canHitCalls;
	public static long CanHitMismatches => _canHitMismatches;
	public static long CanHitLineCalls => _canHitLineCalls;
	public static long CanHitLineMismatches => _canHitLineMismatches;
	public static long CanHitCheckCalls => _canHitCheckCalls;
	public static long CanHitCheckMismatches => _canHitCheckMismatches;

	public static CheckRecorder BeginCheck(Utils.TileActionAttempt check) => new CheckRecorder(check);

	public static bool CompareCanHitWithCheck(Vector2 p1, int w1, int h1, Vector2 p2, int w2, int h2, CheckRecorder recorder, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int count = recorder.Entries.Count;
		CheckEntry* tape = stackalloc CheckEntry[Math.Max(1, count)];
		for (int i = 0; i < count; i++) tape[i] = recorder.Entries[i];
		int status = trs_can_hit_with_check(p1.X, p1.Y, w1, h1, p2.X, p2.Y, w2, h2, tape, count, Main.maxTilesX, Main.maxTilesY, out int raw);
		_canHitCheckCalls++;
		bool rust = raw != 0;
		if (status != 0 || csharp != rust) Compare("CanHitWithCheck", _canHitCheckCalls, ref _canHitCheckMismatches, status, csharp, rust,
			"p1=(" + p1.X + "," + p1.Y + "," + w1 + "," + h1 + ") p2=(" + p2.X + "," + p2.Y + "," + w2 + "," + h2 + ") tape=" + count);
		return PortDiagEnv.RustLive && status == 0 ? rust : csharp;
	}

	public static bool CompareCanHit(Point p1, int w1, int h1, Point p2, int w2, int h2, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_can_hit(p1.X, p1.Y, w1, h1, p2.X, p2.Y, w2, h2, Main.maxTilesX, Main.maxTilesY, out int raw);
		_canHitCalls++;
		bool rust = raw != 0;
		if (status != 0 || csharp != rust) Compare("CanHit", _canHitCalls, ref _canHitMismatches, status, csharp, rust,
			"p1=(" + p1.X + "," + p1.Y + "," + w1 + "," + h1 + ") p2=(" + p2.X + "," + p2.Y + "," + w2 + "," + h2 + ")");
		return PortDiagEnv.RustLive && status == 0 ? rust : csharp;
	}

	public static bool CompareCanHitLine(Vector2 p1, int w1, int h1, Vector2 p2, int w2, int h2, bool csharp)
	{
		if (!TileGridBridge.On) return csharp;
		SolidCollisionBridge.EnsureRules();
		int status = trs_can_hit_line(p1.X, p1.Y, w1, h1, p2.X, p2.Y, w2, h2, Main.maxTilesX, Main.maxTilesY, out int raw);
		_canHitLineCalls++;
		bool rust = raw != 0;
		if (status != 0 || csharp != rust) Compare("CanHitLine", _canHitLineCalls, ref _canHitLineMismatches, status, csharp, rust,
			"p1=(" + p1.X + "," + p1.Y + "," + w1 + "," + h1 + ") p2=(" + p2.X + "," + p2.Y + "," + w2 + "," + h2 + ")");
		return PortDiagEnv.RustLive && status == 0 ? rust : csharp;
	}

	private static void Compare(string name, long call, ref long mismatches, int status, bool csharp, bool rust, string inputs)
	{
		if (status == 0 && csharp == rust) return;
		mismatches++;
		if (_firstMismatch == null)
		{
			_firstMismatch = "MISMATCH " + name + " call=" + call + " " + inputs + " csharp=" + csharp + " rust=" + rust + " status=" + status;
			Console.Error.WriteLine("[CAN-HIT] " + _firstMismatch);
		}
	}

	public static void Report()
	{
		if (!TileGridBridge.On) return;
		Console.WriteLine("[CAN-HIT] CanHit calls=" + _canHitCalls + " mismatches=" + _canHitMismatches);
		Console.WriteLine("[CAN-HIT] CanHitLine calls=" + _canHitLineCalls + " mismatches=" + _canHitLineMismatches);
		Console.WriteLine("[CAN-HIT] CanHitWithCheck calls=" + _canHitCheckCalls + " mismatches=" + _canHitCheckMismatches);
		if (_firstMismatch != null) Console.WriteLine("[CAN-HIT] first=\"" + _firstMismatch + "\"");
	}
}
