using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace Terraria.PortDiag;

// Plan 69, 7g6 s2/s3: the light recorder. The rewriter (mode light-record) puts `LightRecorder.Add` at the start of the two
// `Lighting.AddLight` overloads that reach the engine and `Enter`/`Leave` around the entity update methods, so every light call
// is seen once, with the entity that made it.
//  * LIGHT_RECORD=<path> writes one line per call: tick, context (`npc:83`, `proj:12`, `player`, `item:5`, `dust`, `gore:3`, or `-`
//    outside an update), the calling method, the tile cell and the colour (floats round-trip). The vanilla oracle and the
//    draw-record probe write it; two runs of the same state compare equal.
//  * With the simulation interface on (SimHost.On) each call also goes to the native recorder (`trs_sim_light_record`), which
//    holds it in the snapshot being built (version 36, the snapshot's light list). The managed copy of the tick's list
//    (TickLights) is what the snapshot sweep checks the read-back against.
// The recorder changes nothing in the game: it reads only its arguments.
internal static unsafe class LightRecorder
{
	[StructLayout(LayoutKind.Sequential, Pack = 1)]
	internal struct Row
	{
		public int X, Y;
		public float R, G, B;
	}

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_sim_light_record(int x, int y, float r, float g, float b);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_light_layout(out int row);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] internal static extern int trs_sim_snapshot_read_lights(Row* rows, int capacity, out int count);

	private static readonly string[] Kinds = { "-", "npc", "proj", "player", "item", "dust", "gore" };
	private static readonly int[] _kind = new int[16], _type = new int[16], _index = new int[16];
	private static int _depth;
	private static StreamWriter _log;
	private static bool _logChecked;
	internal static long Calls;
	/// True while the oracle's start-up self-checks run (synthetic entities): no light is logged or listed.
	internal static bool Suppressed;
	/// A differential check (ItemFxDiff) takes the calls instead, while set.
	internal static List<Row> Tap;
	/// A probe that runs updates outside the game loop sets the tick it logs (-1: Main.GameUpdateCount).
	internal static long TickOverride = -1;
	private static uint _flushedAt = uint.MaxValue;
	/// The lights of the open tick, in call order (cleared by BeginTick).
	internal static readonly List<Row> TickLights = new List<Row>();

	public static void Enter(int kind, int type, int index)
	{
		if (_depth < _kind.Length) { _kind[_depth] = kind; _type[_depth] = type; _index[_depth] = index; }
		_depth++;
	}

	public static void Leave()
	{
		if (_depth > 0) _depth--;
	}

	/// The context set by a caller that is not an update method (the effect player, a probe state): replaces the innermost context.
	internal static void Push(int kind, int type, int index) => Enter(kind, type, index);
	internal static void Pop() => Leave();

	internal static string Context()
	{
		if (_depth == 0 || _depth > _kind.Length) return "-";
		int k = _kind[_depth - 1];
		string name = Kinds[k];
		return k == 0 ? "-" : k == 3 || k == 5 ? name : name + ":" + _type[_depth - 1].ToString(CultureInfo.InvariantCulture);
	}

	[MethodImpl(MethodImplOptions.NoInlining)]
	public static void Add(int i, int j, float r, float g, float b)
	{
		if (Tap != null) { Tap.Add(new Row { X = i, Y = j, R = r, G = g, B = b }); return; }
		// The port's start-up laboratory (the projectile lifecycle and kill sweeps run synthetic projectiles at tile 0) is not
		// game play: its lights are neither logged nor part of the tick's list.
		if (Suppressed || LaboratoryGuard.Active) return;
		Calls++;
		if (!_logChecked)
		{
			_logChecked = true;
			string path = Environment.GetEnvironmentVariable("LIGHT_RECORD");
			if (!string.IsNullOrEmpty(path))
			{
				_log = new StreamWriter(path, false) { AutoFlush = false };
				AppDomain.CurrentDomain.ProcessExit += (sender, e) => Flush();
			}
		}
		if (_log != null)
		{
			if (Main.GameUpdateCount % 60u == 0u && Main.GameUpdateCount != _flushedAt) { _flushedAt = Main.GameUpdateCount; _log.Flush(); }
			var ic = CultureInfo.InvariantCulture;
			_log.Write("L\t" + (TickOverride >= 0 ? TickOverride : Main.GameUpdateCount).ToString(ic) + "\t" + Context() + "\t" + Site() + "\t" + i.ToString(ic) + "\t" + j.ToString(ic)
				+ "\t" + r.ToString("R", ic) + "\t" + g.ToString("R", ic) + "\t" + b.ToString("R", ic) + "\n");
		}
		if (SimHost.On)
		{
			TickLights.Add(new Row { X = i, Y = j, R = r, G = g, B = b });
			trs_sim_light_record(i, j, r, g, b);
		}
	}

	// The method that called Lighting.AddLight (the first frame outside Lighting and this class), for the log only.
	private static string Site()
	{
		var trace = new StackTrace(2, false);
		for (int f = 0; f < trace.FrameCount && f < 12; f++)
		{
			var m = trace.GetFrame(f).GetMethod();
			if (m == null || m.DeclaringType == null) continue;
			if (m.DeclaringType.Name == "Lighting" || m.DeclaringType.Name == "LightRecorder") continue;
			return m.DeclaringType.Name + "." + m.Name;
		}
		return "?";
	}

	internal static void BeginTick() => TickLights.Clear();

	/// Close the log (the process end flushes it too).
	internal static void Flush() { if (_log != null) _log.Flush(); }
}
