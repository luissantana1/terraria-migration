using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.Linq;
using System.Text;

namespace Terraria.PortDiag;

/// Measurement only (no behaviour change): PLAYER_TIMING=1 sums the time each part of the player bridge's native call
/// takes (the record, facts and statics packs, the item table, the context repack, the native export calls, the managed
/// CALL bodies, the applies), and the inclusive time per entry. PLAYER_TIMING_CALLERS=1 (with PLAYER_TIMING=1) also counts
/// the first managed frame outside the bridge for the entries in CallerEntries. Off by default: every hook is one static
/// bool read. Report: PlayerTiming.Report, printed by the client play test at its end.
internal static class PlayerTiming
{
	internal static readonly bool On = PortDiagEnv.Get("PLAYER_TIMING") == "1";
	internal static readonly bool Callers = On && PortDiagEnv.Get("PLAYER_TIMING_CALLERS") == "1";

	internal const int RecordPack = 0, Facts = 1, StaticsPack = 2, ItemsBegin = 3, ItemsPack = 4, ItemsApply = 5, Context = 6, ApplyState = 7,
		Input = 8, NativeStart = 9, NativeResume = 10, ManagedCall = 11, FailureApply = 12;
	private static readonly string[] Names =
	{
		"record.pack", "facts.pack", "statics.pack", "items.begin", "items.pack", "items.applyDirty", "context.repack", "apply.state",
		"input", "native.start (Rust)", "native.resume (Rust)", "managed.CALL bodies", "failure.apply",
	};
	private static readonly long[] _ticks = new long[Names.Length], _calls = new long[Names.Length];
	private static readonly long[] _entryTicks = new long[PlayerEntry.Slots], _entryCalls = new long[PlayerEntry.Slots];
	/// The entries whose managed callers are counted (the three hot leaf queries of the run that found the slow path).
	private static readonly HashSet<int> CallerEntries = new HashSet<int> { 238, 451, 483 };
	private static readonly Dictionary<string, long> _callers = new Dictionary<string, long>();

	internal static long Now() => On ? Stopwatch.GetTimestamp() : 0L;

	internal static void Add(int category, long start)
	{
		if (!On) return;
		_ticks[category] += Stopwatch.GetTimestamp() - start;
		_calls[category]++;
	}

	private static readonly Dictionary<string, long> _commands = new Dictionary<string, long>();
	/// Counts one command by the entry that yielded it (kind and first argument): each one costs a record apply and pack.
	internal static void Command(int entry, int kind, int id)
	{
		if (!On) return;
		string key = "entry " + entry + " kind " + kind + " id " + id;
		_commands[key] = _commands.TryGetValue(key, out long n) ? n + 1 : 1;
	}

	private static long _repacks;
	/// Counts one repack of the context tables (all players, NPCs and projectiles).
	internal static void Repack() { if (On) _repacks++; }

	internal static void Entry(int entry, long start)
	{
		if (!On || entry < 0 || entry >= _entryTicks.Length) return;
		_entryTicks[entry] += Stopwatch.GetTimestamp() - start;
		_entryCalls[entry]++;
	}

	/// The first frame outside the player bridge (Terraria.PortDiag) that called the entry, with the frame names above it.
	internal static void Caller(int entry)
	{
		if (!Callers || !CallerEntries.Contains(entry)) return;
		StackFrame[] frames = new StackTrace(2, false).GetFrames() ?? Array.Empty<StackFrame>();
		string where = "unknown";
		for (int i = 0; i < frames.Length; i++)
		{
			System.Reflection.MethodBase m = frames[i].GetMethod();
			string type = m?.DeclaringType?.FullName ?? "";
			if (type.StartsWith("Terraria.PortDiag", StringComparison.Ordinal) || type.Length == 0) continue;
			where = type + "." + m.Name;
			if (i + 1 < frames.Length) { var up = frames[i + 1].GetMethod(); where += " < " + (up?.DeclaringType?.Name ?? "?") + "." + (up?.Name ?? "?"); }
			break;
		}
		string key = entry + " " + where;
		_callers[key] = _callers.TryGetValue(key, out long n) ? n + 1 : 1;
	}

	/// The report: per component the total ms and the ms per game update (`updates` is the run's GameUpdateCount delta).
	internal static string Report(long updates)
	{
		var sb = new StringBuilder();
		double freq = Stopwatch.Frequency;
		sb.AppendLine("[PLAYER-TIMING] updates=" + updates + " (ms per update in brackets)");
		for (int c = 0; c < Names.Length; c++)
		{
			double ms = _ticks[c] * 1000.0 / freq;
			sb.AppendLine("[PLAYER-TIMING] " + Names[c] + " calls=" + _calls[c] + " ms=" + ms.ToString("F1", CultureInfo.InvariantCulture)
				+ " [" + (updates > 0 ? (ms / updates).ToString("F4", CultureInfo.InvariantCulture) : "n/a") + "]");
		}
		var top = Enumerable.Range(0, _entryTicks.Length).Where(e => _entryCalls[e] > 0).OrderByDescending(e => _entryTicks[e]).Take(30);
		foreach (int e in top)
		{
			double ms = _entryTicks[e] * 1000.0 / freq;
			sb.AppendLine("[PLAYER-TIMING] entry " + e + " (" + PlayerBridge.PlaytestUnitName(e) + ") calls=" + _entryCalls[e] + " inclusiveMs=" + ms.ToString("F1", CultureInfo.InvariantCulture)
				+ " usPerCall=" + (_entryCalls[e] > 0 ? (ms * 1000.0 / _entryCalls[e]).ToString("F2", CultureInfo.InvariantCulture) : "n/a"));
		}
		sb.AppendLine("[PLAYER-TIMING] context repacks=" + _repacks);
		foreach (var kv in _commands.OrderByDescending(kv => kv.Value).Take(40)) sb.AppendLine("[PLAYER-TIMING] command " + kv.Key + " count=" + kv.Value);
		foreach (var kv in _callers.OrderByDescending(kv => kv.Value).Take(24))
			sb.AppendLine("[PLAYER-TIMING] caller " + kv.Key + " count=" + kv.Value);
		return sb.ToString();
	}
}
